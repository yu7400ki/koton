# Logo

`tools/logo/build.py` draws every image in this directory, and the launcher icons of the Android samples.

- `logo.svg` and `logo-dark.svg` have the shape and the name, for light and dark backgrounds.
- `icon.svg` is a square without rounded corners, for places that cut the icon out themselves.

## Shapes

A shape is a frame that two gaps divide into a stem and two arms. The gaps follow two lines of a grid whose middle is turned.

| Frame | Use |
| --- | --- |
| Square with rounded corners | Beside the name |
| Superellipse, \|`x`\|³ + \|`y`\|³ = (side / 2)³ | In icons: `icon.svg`, and `android:icon` |
| Circle | In round icons: `android:roundIcon` |

Android takes `android:roundIcon` where `config_useRoundIcon` is true, whatever the shape of the icons is. A launcher can also take it by itself: the Pixel launcher of Android 16 does so for its round icons. Everywhere else, `android:icon` is cut out as a circle or as another shape. In a circle with a diameter of 72 dp, the margin around the superellipse is between 5.7 dp and 9 dp wide.

The grid is a square from -1 to 1 in `u` to the right and `v` down. The point (`u`, `v`) turns around `c` = (0.05, 0.1) as follows:

- `x` = (`u` - 0.05) / 0.95 to the right of `c`, and / 1.05 to its left. `y` = (`v` - 0.1) / 0.9 below `c`, and / 1.1 above it.
- `r` = (|`x`|^2.5 + |`y`|^2.5)^(1/2.5), at most 1.
- The angle is `a` (1 - `r`²)^1.5. `a` is the upper turn where `y` is less than -0.4 and the lower turn where it is more than 0.4. Between them it changes by 3`t`² - 2`t`³, where `t` = (`y` + 0.4) / 0.8.

A negative angle is counterclockwise. The grid is larger than the frame. It moves to the right by the shift, and then tilts around the center of the frame.

| Value | Square | Superellipse and circle |
| --- | --- | --- |
| Side of the frame | 56.48 | 54, and 55 for the circle |
| Side of the grid | 63.28 | 60 |
| Shift of the grid | 0 | 3 |
| Tilt of the grid | 0° | 8° |
| Upper turn | -45° | -45° |
| Lower turn | -34° | -34° |
| Line between the stem and the arms, `u` | -0.255 | -0.275 |
| Line between the arms, `v` | -0.075 | -0.075 |
| Width of the gaps | 2.8 | 2.5 |
| Radius of the corners at the gaps | 1.4 | 1.8 |
| Radius of the corners of the frame | 3.2 | |

Small icons have wider gaps. At 24 px the width is 3. At 16 px it is 4.2, the radius of the corners at the gaps is 1.3, and the turns are -35° and -20°.

## Sizes

In a launcher icon the unit of the superellipse and the circle is 1 dp. The visible part of that icon has a side of 72 dp, so the side of the frame is about 75% of the side of an icon. In small icons it is a whole number of pixels: 36 of 48, 22 of 28, 18 of 24, and 12 of 16.

Beside the name, the side of the square is 48 for letters of 44, and the space between them is 15. The square and the letter k have their middles at the same height. The letters are 0.88 closer together than those of the font.

## The book

The icon of `android/aozora` has a paperback of 41 by 56 dp, which opens to the right as books with vertical lines do. The superellipse on its cover has a side of 24.84 dp, with the values above. The monochrome icon has the shape cut out of the cover, and a gap of 1.6 dp beside the spine.

## Colors

| Part | Light background | Dark background and icons |
| --- | --- | --- |
| Stem and lower arm | `#1d3b6b` | `#f3f1ec` |
| Upper arm | `#2a9d9a` | `#5dbbb7` |
| Name | `#1f2328` | `#f0f6fc` |

The background of the icons is `#1d3b6b`. The cover of the book is `#f3f1ec` and its spine `#5dbbb7`, with the colors for a light background on it.

## License

The letters are outlines of IBM Plex Sans JP Bold, which has the SIL Open Font License 1.1. That license does not apply to images made with the font.
