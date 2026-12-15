//! The items of one Rust source file, for the Track O ratchet (#514).
//!
//! Reads the file's text on standard input, parses it with `syn` and prints
//! one JSON object on standard output:
//!
//! * `fns`: every function with a body, `[name, fn, open, close, owner,
//!   trait]`: the offsets of its `fn` keyword, its body's `{` and the end of
//!   its body's `}`, and the type and trait of the innermost `impl` block
//!   it is defined in (`null` outside one);
//! * `fields`: every named field of a struct, `[at, "Struct.field",
//!   owner]`: the offset of the field's name (after a raw identifier's
//!   `r#`) and the offset of its struct's body, which tells two structs of
//!   one name apart;
//! * `decls`: every trait method declared without a body, `[from, to,
//!   "Trait::method", owner]`: from its `fn` keyword to the end of its `;`,
//!   and the offset of its trait's body;
//! * `macros`: the body of every `macro_rules!` definition, `[from, to]`,
//!   which is not parsed: what it defines belongs to no function (#521
//!   review).
//!
//! A trait's default method is in no `impl` block; any other function's
//! owner is the innermost `impl` block around it. A leading byte-order mark
//! counts as one character, as in Python (#521 review).
//!
//! Offsets count characters (Unicode scalar values) from the start of the
//! text, as Python indexes a string. A function or item inside a macro's
//! body is not parsed: the ratchet counts such positions as outside every
//! function. A file that does not parse is an error.

use proc_macro2::{LineColumn, Span};
use std::io::Read;
use syn::ext::IdentExt;
use syn::visit::{self, Visit};

struct Items {
    /// the character offset at which each line starts
    lines: Vec<usize>,
    /// characters before the parsed text (a byte-order mark)
    shift: usize,
    /// the `impl` blocks around the current item: (type, trait)
    impls: Vec<(Option<String>, Option<String>)>,
    /// the traits around the current item: (name, body offset)
    traits: Vec<(String, usize)>,
    fns: Vec<String>,
    fields: Vec<String>,
    decls: Vec<String>,
    macros: Vec<String>,
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_opt(s: &Option<String>) -> String {
    s.as_deref().map_or_else(|| "null".to_string(), json_str)
}

/// The last segment of a path: `a::b::Kit<T>` is `Kit`.
fn last_segment(path: &syn::Path) -> Option<String> {
    path.segments.last().map(|s| s.ident.unraw().to_string())
}

impl Items {
    fn at(&self, lc: LineColumn) -> usize {
        self.shift + self.lines[lc.line - 1] + lc.column
    }

    fn start(&self, span: Span) -> usize {
        self.at(span.start())
    }

    fn end(&self, span: Span) -> usize {
        self.at(span.end())
    }

    fn function(&mut self, sig: &syn::Signature, block: &syn::Block, in_impl: bool) {
        let (owner, tr) =
            if in_impl { self.impls.last().cloned().unwrap_or((None, None)) } else { (None, None) };
        let braces = block.brace_token.span;
        self.fns.push(format!(
            "[{}, {}, {}, {}, {}, {}]",
            json_str(&sig.ident.unraw().to_string()),
            self.start(sig.fn_token.span),
            self.start(braces.open()),
            self.end(braces.close()),
            json_opt(&owner),
            json_opt(&tr),
        ));
    }
}

impl<'ast> Visit<'ast> for Items {
    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        let owner = match &*i.self_ty {
            syn::Type::Path(p) => last_segment(&p.path),
            _ => None,
        };
        let tr = i.trait_.as_ref().and_then(|(_, path, _)| last_segment(path));
        self.impls.push((owner, tr));
        visit::visit_item_impl(self, i);
        self.impls.pop();
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        self.function(&f.sig, &f.block, true);
        visit::visit_item_fn(self, f);
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        self.function(&f.sig, &f.block, true);
        visit::visit_impl_item_fn(self, f);
    }

    fn visit_item_trait(&mut self, t: &'ast syn::ItemTrait) {
        let body = self.start(t.brace_token.span.open());
        self.traits.push((t.ident.unraw().to_string(), body));
        visit::visit_item_trait(self, t);
        self.traits.pop();
    }

    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        match (&f.default, &f.semi_token) {
            // a trait's default method is in no `impl` block; a function
            // nested in it keeps the innermost one around it
            (Some(block), _) => self.function(&f.sig, block, false),
            (None, Some(semi)) => {
                if let Some((name, body)) = self.traits.last().cloned() {
                    self.decls.push(format!(
                        "[{}, {}, {}, {}]",
                        self.start(f.sig.fn_token.span),
                        self.end(semi.span),
                        json_str(&format!("{}::{}", name, f.sig.ident.unraw())),
                        body,
                    ));
                }
            }
            (None, None) => {}
        }
        visit::visit_trait_item_fn(self, f);
    }

    fn visit_item_macro(&mut self, m: &'ast syn::ItemMacro) {
        if m.mac.path.is_ident("macro_rules") {
            let span = m.mac.delimiter.span();
            self.macros.push(format!("[{}, {}]", self.start(span.open()), self.end(span.close())));
        }
        visit::visit_item_macro(self, m);
    }

    fn visit_item_struct(&mut self, s: &'ast syn::ItemStruct) {
        if let syn::Fields::Named(named) = &s.fields {
            let body = self.start(named.brace_token.span.open());
            for field in &named.named {
                let Some(ident) = &field.ident else { continue };
                let raw = ident.to_string().starts_with("r#");
                let at = self.start(ident.span()) + if raw { 2 } else { 0 };
                self.fields.push(format!(
                    "[{}, {}, {}]",
                    at,
                    json_str(&format!("{}.{}", s.ident.unraw(), ident.unraw())),
                    body,
                ));
            }
        }
        visit::visit_item_struct(self, s);
    }
}

fn main() {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).expect("read the source on standard input");
    // `syn` drops a leading byte-order mark before it counts columns
    let body = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let shift = text.chars().count() - body.chars().count();
    let file = match syn::parse_file(body) {
        Ok(file) => file,
        Err(e) => {
            let at = e.span().start();
            eprintln!("track-o-items: {}:{}: {}", at.line, at.column + 1, e);
            std::process::exit(1);
        }
    };
    let mut lines = vec![0];
    for (i, c) in body.chars().enumerate() {
        if c == '\n' {
            lines.push(i + 1);
        }
    }
    let mut items = Items {
        lines,
        shift,
        impls: Vec::new(),
        traits: Vec::new(),
        fns: Vec::new(),
        fields: Vec::new(),
        decls: Vec::new(),
        macros: Vec::new(),
    };
    items.visit_file(&file);
    println!(
        "{{\"fns\": [{}], \"fields\": [{}], \"decls\": [{}], \"macros\": [{}]}}",
        items.fns.join(", "),
        items.fields.join(", "),
        items.decls.join(", "),
        items.macros.join(", ")
    );
}
