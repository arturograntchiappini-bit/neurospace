# Logo

A pixel-art «[N]» in two colours (tile `#1A6AE0`, mark `#FFFFFF`).

`neurospace-32.txt` (art for 32 px and up) and `neurospace-16.txt` (hand-drawn for 16 and 48 px) are the only sources: `.` transparent, `#` tile, `o` mark. Every other file here is generated and must be regenerated, never edited by hand:

```sh
python3 -I render.py
```

It writes `neurospace.svg` (and `neurospace-16.svg`), `neurospace-{16,32,48,64,128,256,512,1024}.png` (integer nearest-neighbour scaling, no resampling) and `neurospace.ico` (PNG-compressed 16, 32, 48, 64, 128, 256). Python 3 standard library only; a rerun must leave `git diff` empty.

Uses: the 256 px PNG is embedded in `neurospace` (window icon and welcome logo); the `.ico` is the Windows resource of `neurospace.exe` (`crates/ns-app/build.rs`).
