<p align="center"><img src="docs/icon.svg" width="76" alt=""></p>

<h1 align="center">Doodlewright</h1>

<p align="center">Turns phone photos of paper drawings into clean, lined-up game sprites.<br>Free, open source, one program. Your photos stay on your computer.</p>

<p align="center"><a href="#get-it">Get it</a> · <a href="#how-it-works">How it works</a> · <a href="#without-the-window">Without the window</a> · <a href="#what-it-cannot-do">What it cannot do</a></p>

<p align="center">
<img src="docs/walk.webp" width="860" alt="On the left, eight photos of a drawn figure, each taken from another angle and with a shadow. On the right, the same figure walks on the spot, without paper and without a jump."><br>
<sub>The real program with its example. The photos are made up, see <a href="#how-well-it-works">below</a>.</sub>
</p>

Draw every step of a walk on paper and take a photo of each. The photos are crooked, one has your shadow on it, and the figure is somewhere else on every sheet. Doodlewright lays the sheets flat, evens out the light, takes away the paper and puts the drawings over each other, so that the animation does not jump. You do not need a scanner, a light table or punched paper.

## How it works

1. **Photo.** Drop photos or a folder on the window. The sheet is found and laid flat. If a corner is wrong, drag it.
2. **Cut out.** Shadows and coloured light go, the paper becomes see-through, the colours of pencil, ink and crayon stay. White inside a closed outline stays white, or not, as you like. One drawing per photo or many on one page, both are found. Join, split, draw and delete frames by hand.
3. **Line up.** By the feet, by the middle, by the best match with the frame before, or by the edges of the paper. With onion skin, and by hand with the mouse or the arrow keys.
4. **Play.** Before and after next to each other, with a speed, and frames that stay longer.
5. **Export.** PNGs of the same size, a sprite sheet with JSON, and `SpriteFrames` for Godot 4.

![Eight drawings on one page, each found and in its own frame](docs/cut-out.png)

| | |
| --- | --- |
| ![The sheet on a photo with its four corners](docs/photo.png) | ![A frame over the one before it, in red](docs/line-up.png) |
| The four corners of the sheet, found by the program. Drag them if they are wrong. | Onion skin: the frame before shines through in red. All stand on the dashed line. |

Every change can be undone. The photos themselves are never changed.

## Get it

**Windows:** download [doodlewright-windows-x64.zip](https://github.com/diellirexhaj/doodlewright/releases/latest/download/doodlewright-windows-x64.zip), unpack it and start `doodlewright.exe`. Nothing gets installed. The file is not signed, so Windows may show "Windows protected your PC". Choose *More info*, then *Run anyway*.

**Or build it** with [Rust](https://rustup.rs) 1.95 or newer:

```
git clone https://github.com/diellirexhaj/doodlewright
cd doodlewright
cargo run --release
```

Then press *Try the example*, or drop your own photos on the window. It needs a graphics card with OpenGL.

**Best photos:** the whole sheet in the picture, on a table that is darker than the paper, in daylight. JPEG, PNG, WebP, TIFF and BMP can be read. HEIC cannot: set the iPhone camera to *Most Compatible*, or send the photos as JPEG.

## Without the window

`doodle` does the same in a script:

```
doodle make walk_1.jpg walk_2.jpg walk_3.jpg --out sprites
doodle make photos/ --name hero --height 256 --fps 12 --line-up feet
doodle check photos/ --json
```

`make` writes `hero_01.png`, `hero_02.png` and so on, `hero.png` with all frames, `hero.json` with their places and `hero.tres` for Godot. `--save hero.doodle` also writes a project that the window opens, for corrections by hand. `doodle make --help` lists all options.

| Exit code | |
| --: | --- |
| 0 | done |
| 1 | done, but at least one photo had no drawing on it |
| 2 | wrong use, or a file that cannot be read or written |

**In Godot 4:** copy `hero.png` and `hero.tres` into the same folder of your project, and drag `hero.tres` to *Sprite Frames* of an `AnimatedSprite2D`. The `.tres` is about 1.5 kB and only points to the sheet. **Other engines:** the JSON has the shape that many loaders know from Aseprite and TexturePacker (hash).

## How well it works

**No real phone photo has gone through this program yet.** The numbers come from photos that the tests make up: a drawing with a known outline, on a wooden, dark or blue table, tilted, with shadows, warm or cold light, noise, blur and JPEG. So the right answer is known for every pixel. Real paper has folds, real cameras do more to a picture, and both can be worse.

| Nine photos in different light, 5 to 10 megapixels | Best | Worst |
| --- | --: | --: |
| Corner of the sheet, off by | 0.09 ‰ of the photo | 0.43 ‰ |
| Cut-out that is the same as the original | 99.4 % | 99.1 % |
| Paper left over, per million pixels | 0 | 49 (shadow with a sharp edge) |
| Drawing that got lost | 0 % | 0 % |
| Colour, off by, of 255 | 2.9 | 6.1 (deep shadow) |

| Eight photos of a walk, biggest error in the height of the figure | Sideways | Ground |
| --- | --: | --: |
| Not lined up | 3.7 % | 4.3 % |
| Lined up by the feet | **0.2 %** | **0.1 %** |

One photo of 12 megapixels with eight drawings takes 2 seconds, from the file to the finished sprites (Ryzen 5 5500, 6 cores).

The Godot file was loaded in Godot 4.8, and every frame was compared with its single PNG, pixel by pixel.

## What it cannot do

- **Lined, squared or coloured paper.** It was not tried. The lines will most likely count as drawing.
- **White paper on a white table.** The sheet is not found then. Set the corners by hand.
- **Drawings that touch.** They are found as one. Split them by hand, along a straight line.
- **Curled or folded sheets.** Only flat ones are laid flat.
- **White chalk on black paper.** The program looks for dark on light.
- **Draw.** There is no brush. A line that is missing has to be fixed in another program.
- Closed outlines with a large gap are not filled. Raise *Close gaps up to*, or close the line on paper.
- Only Windows 11 has been tried by hand. On Linux the automatic tests also drive the window, on a virtual screen. On macOS the tests pass, but nobody has looked at the window.

## Other tools

- **[Paper Sprite-o'matic](https://comigo.itch.io/paper-sprite-o-matic)** is free and runs in the browser, so there is nothing to install. It cleans and crops drawings too. You set the frames by hand, it does not turn them, and its page advises against shadows. If you have a scanner and a few drawings, it may be all you need.
- **GIMP, Krita or Photopea** can do all of this by hand and much more, one picture after the other.
- **Scanner and punched paper** is how animators have done it for a hundred years, and several free programs line up such scans by the holes. That is more exact than any photo.

## How it is built

| Crate | What is in it |
| --- | --- |
| `engine` | finding the sheet, light, cleaning, finding and lining up drawings, files. No window, no `unsafe` |
| `sample` | draws the made-up drawings and takes made-up photos of them, for the tests and the example |
| `ui` | the window, with [egui](https://github.com/emilk/egui) |
| `app` | the two programs, `doodlewright` and `doodle` |

`cargo test --workspace` runs all tests, in a few minutes. No machine learning: every step is a rule that you can read.

## License

MIT. The fonts are Inter, under the SIL Open Font License, and Hack, which comes with egui. The licences of all packages inside the program are in [THIRD-PARTY.md](THIRD-PARTY.md).
