# Track R R4 · Items, equipment and town

The Rust donor is `a4ccd0db06a35f680074a6a0218f1c5ab18285bf` from #114, built
against Angband `c14fa18b0c94c29904ce834f243a5d2af1152935`. R4 starts at the
accepted R3 merge `5f7f9f0f3cd9038e96c49d5fad7aae77bbd98b6b`.
[Track R roadmap](https://github.com/diegoami/borg-rs/issues/115) ·
[R4 issue and evidence](https://github.com/diegoami/borg-rs/issues/118)

| Decision | Typed inputs and donor rules | Native execution and observations |
| --- | --- | --- |
| Device readiness | Device skill, confusion, item level and action. Failure uses tenths of a percent. Keep the 500 and 650 boundaries, recall and teleport exceptions, and the dragon-armour divisor guard. | Inventory lookup and charge presence precede failure evaluation. A selected item uses its existing note and key sequence. |
| Pack and activations | Choose the smallest matching aware pack stack. The later slot wins quantity ties. Equipped ring, dragon armour and general activation checks keep their separate quantity and timeout rules. | The equipment scan keeps slot order. The first ready activation queues its two keys once. Priced and charged pack lookups retain their native callers. |
| Equipment trials | Use native power and danger scores. Regular wear requires a 50-point margin and no danger increase. A full ring swap has its own tie and zero-danger rules. For emergency swaps a weapon wins equal danger. | The trial copies from the safe inventory, evaluates once and restores the complete pack and equipment items. The temporary hole is cleared by quantity, matching the donor. |
| Prices and bundle quantities | Use the donor's stack or unit basis, store side, black-market adjustment, rounding and purse limits. Gold at least 250 and value at most 5 allow bundles of up to five ammo or three food. | Object values, charge properties, stock and options are read at the existing boundary. Home prices are zero. |
| Shop and home trials | Purchases, home retrieval and home deposits require a strict power improvement. A shop sale may win an equal-power tie if its item is cheaper. | Native trial code computes power, moves charges and restores wares and inventory. Receipts cover the restored slots at each routed decision. |
| Transaction commands | Purchase uses the store menu target and the donor's purchase prompts. Sale uses the pack target, optional bundle quantity and the appropriate confirmation. | A single execution queues the chosen keys and clears the goals. The receipt verifies the actual queue. The gameplay gate compares returned keys and per-key gold, pack and equipment state against the donor. |

`check` and `switch` are compared with the pinned Rust donor in four fresh, six
saved and eighteen Zoo starts. Unit controls cover uncommon thresholds and
prompt shapes. The gate rejects incomplete trial restoration and a command
queue that differs from the planned sequence. The R4 issue links the exact
commit and receipts for each slice. The R5 review includes this evidence.

The native routines still calculate inventory, equipment and home power,
populate store snapshots and perform temporary item mutation. The parity
streams cover keys, messages, player state and outcome. They do not compare
all private Borg state or full store stock in the donor.
