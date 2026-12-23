# Motion capture sources

Data: Carnegie Mellon University Graphics Lab Motion Capture Database, http://mocap.cs.cmu.edu
BVH conversion by Bruce Hahne (cgspeed.com), who adds no restrictions.

## Licence, as published by CMU

Read on 2026-12-23 from Internet Archive copies (the site itself refused the connection).

FAQ (copy of 2025-01-19): "The motion capture data may be copied, modified, or redistributed
without permission."

Front page (copy of 2025-01-07): "This data is free for use in research projects. You may include
this data in commercially-sold products, but you may not resell this data directly, even in
converted form."

## Acknowledgment requested by CMU

The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with
funding from NSF EIA-0196217.

## Bundled clips

BVH files from https://github.com/una-dinosauria/cmu-mocap (data/), downloaded 2026-12-23 and cut with
`examples/bvh2motion.rs`. Step times are the moments a moving foot comes to rest.

| File | Source | Seconds of the source |
|---|---|---|
| `lambada.motion` | 55_02 | 0.5 – 17.9 |
| `salsa_1.motion` | 60_01 | 1.6 – 16.6 |
| `salsa_2.motion` | 60_08 | 4.3 – 20.6 |
| `pirouette.motion` | 05_02 | 0.5 – 9.3 |
