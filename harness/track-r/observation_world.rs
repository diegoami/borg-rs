fn track_r_world_trace(st: &BorgState) {
    use crate::borg_headers::borg_trait_h::{
        BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_CURSP, BI_GOLD, BI_ISAFRAID, BI_ISBLIND,
        BI_ISCONFUSED, BI_ISCUT, BI_ISFIXEXP, BI_ISFIXLEV, BI_ISFORGET, BI_ISFULL,
        BI_ISGORGED, BI_ISHEAVYSTUN, BI_ISHUNGRY, BI_ISIMAGE, BI_ISPARALYZED, BI_ISPOISONED,
        BI_ISSTUDY, BI_ISSTUN, BI_ISWEAK, BI_MAXCLEVEL, BI_MAXDEPTH, BI_MAXHP, BI_MAXSP,
    };

    fn fingerprint(values: impl IntoIterator<Item = i64>) -> u64 {
        values.into_iter().fold(0xcbf29ce484222325, |hash, value| {
            (hash ^ value as u64).wrapping_mul(0x100000001b3)
        })
    }

    let (reads_hash, reads_counts) = engine::fixture_take_reads();
    eprint!("track-r-reads {reads_hash:016x}");
    for count in reads_counts {
        eprint!(" {count}");
    }
    eprintln!();
    let (width, height) = engine::cave_size();
    // The fingerprint needs the dimensions. Exclude its own read from the next update.
    engine::fixture_take_reads();
    let grids = fingerprint((0..height).flat_map(|y| {
        (0..width).flat_map(move |x| {
            let grid = st.cave.grid(x, y);
            [
                i64::from(grid.feat), i64::from(grid.info),
                i64::from(grid.trap), i64::from(grid.glyph),
                i64::from(grid.web), i64::from(grid.store),
                i64::from(grid.take), i64::from(grid.kill), i64::from(grid.xtra),
            ]
        })
    }));
    let monsters = fingerprint(st.kills.kills.iter().take(st.kills.nxt as usize).flat_map(|kill| {
        let fields = [
            i64::from(kill.r_idx), i64::from(kill.known), i64::from(kill.awake),
            i64::from(kill.confused), i64::from(kill.afraid), i64::from(kill.quiver),
            i64::from(kill.stunned), i64::from(kill.poisoned), i64::from(kill.seen),
            i64::from(kill.used), i64::from(kill.pos.x), i64::from(kill.pos.y),
            i64::from(kill.ox), i64::from(kill.oy), i64::from(kill.speed),
            i64::from(kill.moves), i64::from(kill.ranged_attack), i64::from(kill.power),
            i64::from(kill.injury), i64::from(kill.other), i64::from(kill.level),
            i64::from(kill.when), i64::from(kill.m_idx),
        ];
        fields.into_iter().chain(kill.spell.iter().copied().map(i64::from))
            .chain(kill.spell_flags.iter().copied().map(i64::from))
    }));
    let objects = fingerprint(st.takes.takes.iter().take(st.takes.nxt as usize).flat_map(|take| [
        i64::from(take.kidx), i64::from(take.known), i64::from(take.seen),
        i64::from(take.extra), i64::from(take.orbed), i64::from(take.x), i64::from(take.y),
        i64::from(take.when), i64::from(take.value), i64::from(take.tval),
    ]));
    let inventory = fingerprint(st.items.items.iter().flat_map(|item| [
        i64::from(item.kind), i64::from(item.iqty), i64::from(item.tval), i64::from(item.sval),
        i64::from(item.pval), i64::from(item.aware), i64::from(item.ident), i64::from(item.needs_ident),
    ]));
    let detections = fingerprint([
        &st.update.detect_wall, &st.update.detect_trap,
        &st.update.detect_door, &st.update.detect_evil, &st.update.detect_obj,
    ].into_iter().flat_map(|panel| panel.iter().flat_map(|row| row.iter().copied().map(i64::from))));
    let uniques = fingerprint([
        i64::from(st.prepared.numb_live_unique),
        i64::from(st.prepared.first_living_unique),
        i64::from(st.prepared.depth_hunted_unique),
    ].into_iter().chain(st.kills.race_death.iter().copied().map(i64::from)));
    let player = fingerprint([
        BI_CLEVEL, BI_MAXCLEVEL, BI_ISFIXLEV, BI_ISFIXEXP, BI_CDEPTH, BI_MAXDEPTH,
        BI_CURHP, BI_MAXHP, BI_CURSP, BI_MAXSP, BI_GOLD, BI_ISWEAK, BI_ISHUNGRY,
        BI_ISFULL, BI_ISGORGED, BI_ISBLIND, BI_ISCONFUSED, BI_ISAFRAID, BI_ISPOISONED,
        BI_ISCUT, BI_ISSTUN, BI_ISHEAVYSTUN, BI_ISIMAGE, BI_ISSTUDY, BI_ISPARALYZED, BI_ISFORGET,
    ].into_iter().map(|id| i64::from(st.borg.tr(id))).chain([i64::from(st.borg.goal.recalling)]));
    let shops = fingerprint(st.store.shops.iter().flat_map(|shop| shop.ware.iter().flat_map(|item| [
        i64::from(item.kind), i64::from(item.iqty), i64::from(item.tval),
        i64::from(item.sval), i64::from(item.cost), i64::from(item.aware),
        i64::from(item.flavour_aware), i64::from(item.needs_ident),
    ])));
    let active_monsters = st.kills.kills.iter().take(st.kills.nxt as usize)
        .filter(|kill| kill.r_idx != 0).count();
    let active_objects = st.takes.takes.iter().take(st.takes.nxt as usize)
        .filter(|take| take.kidx != 0).count();
    eprintln!(
        "track-r-world {} {} {} {} {} {} {} {} {grids:016x} {monsters:016x} {objects:016x} {inventory:016x} {detections:016x} {uniques:016x} {player:016x} {shops:016x} {active_monsters} {active_objects}",
        st.borg.time.now, st.borg.tr(BI_CDEPTH), st.borg.c.x, st.borg.c.y,
        width, height, st.core.w_x, st.core.w_y,
    );
}
