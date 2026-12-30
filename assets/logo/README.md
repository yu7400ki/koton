# Logo

`tools/logo/build.py` draws every image in this directory, and the launcher icon of the Android sample.

- `logo.svg` and `logo-dark.svg` have the shape and the name, for light and dark backgrounds.
- `icon.svg` is a square without rounded corners, for places that cut the icon out themselves.

## Shape

The shape is a square frame that two gaps divide into a stem and two arms. The gaps follow two lines of a grid whose middle is turned.

The grid is a square from -1 to 1 in `u` to the right and `v` down. The point (`u`, `v`) turns around `c` = (0.05, 0.1) as follows:

- `x` = (`u` - 0.05) / 0.95 to the right of `c`, and / 1.05 to its left. `y` = (`v` - 0.1) / 0.9 below `c`, and / 1.1 above it.
- `r` = (|`x`|^2.5 + |`y`|^2.5)^(1/2.5), at most 1.
- The angle is `a` (1 - `r`²)^1.5. `a` is the upper turn where `y` is less than -0.4 and the lower turn where it is more than 0.4. Between them it changes by 3`t`² - 2`t`³, where `t` = (`y` + 0.4) / 0.8.

A negative angle is counterclockwise. The grid and the frame have the same center, and the grid is larger than the frame.

| Value | Regular | 24 px | 16 px |
| --- | --- | --- | --- |
| Side of the frame | 56.48 | 56.48 | 56.48 |
| Side of the grid | 63.28 | 63.28 | 59.28 |
| Upper turn | -45° | -45° | -35° |
| Lower turn | -34° | -34° | -20° |
| Line between the stem and the arms, `u` | -0.255 | -0.255 | -0.28 |
| Line between the arms, `v` | -0.075 | -0.075 | -0.08 |
| Width of the gaps | 2.8 | 3.4 | 4.7 |
| Radius of the corners at the gaps | 1.4 | 1.4 | 1 |
| Radius of the corners of the frame | 3.2 | 3.2 | 2.4 |

## Sizes

The side of the frame is 71% of the side of a square icon, and 65% of the diameter of a round one. In small icons it is a whole number of pixels: 34 of 48, 20 of 28, 18 of 24, and 12 of 16. In the launcher icon it is 48 of 108 dp.

Beside the name, the side of the frame is 48 for letters of 44, and the space between them is 15. The frame and the letter k have their middles at the same height. The letters are 0.88 closer together than those of the font.

## Colors

| Part | Light background | Dark background and icons |
| --- | --- | --- |
| Stem and lower arm | `#1d3b6b` | `#f3f1ec` |
| Upper arm | `#2a9d9a` | `#5dbbb7` |
| Name | `#1f2328` | `#f0f6fc` |

The background of the icons is `#1d3b6b`.

## License

The letters are outlines of IBM Plex Sans JP Bold, which has the SIL Open Font License 1.1. That license does not apply to images made with the font.
