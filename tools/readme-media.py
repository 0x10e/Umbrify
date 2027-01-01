# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow==12.3.0", "resvg-py==0.5.0"]
# ///
"""Makes every picture of the README in docs/media. No window, no account, no sound.

    uv run tools/readme-media.py [--lab <umbrify-lab>] [--only banner,modes]

Every song, name and cover in them is made up and drawn by umbrify-lab, so that no picture shows work of others. The font is
Figtree, not the one of Spotify. Needs a built umbrify-lab. The walks are in tools/readme-media.
"""
import argparse
import os
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont
from resvg_py import svg_to_bytes

ROOT = Path(__file__).resolve().parent.parent
OUT, WALKS = ROOT / "docs" / "media", ROOT / "tools" / "readme-media"
OWN = ["--theme", "umbrify", "--heard"]
LARGE = OWN + ["--scale", "2", "--size", "2560x1600"]
ALBUM, LIST = "/album/showcase", "/playlist/showcase"
MODES = {"Glass": "Liquid Glass", "Deck": "Deck", "Compact": "Compact", "Efficient": "Efficient"}
# In KB. The films may be larger.
MOST, FILMS = 500, {"demo": 4000, "umbra": 2000}


class Maker:
    def __init__(self, lab, box):
        self.lab, self.box = lab, Path(box)

    def draw(self, name, *args):
        """One picture of the window."""
        to = self.box / f"{name}.png"
        env = {**os.environ, "UMBRIFY_SILENT_AUDIO": "1", "MSYS_NO_PATHCONV": "1"}
        subprocess.run([self.lab, "--showcase", "--open-fonts", *args, "--png", str(to)], check=True, env=env)
        return Image.open(to).convert("RGB")

    def film(self, name, walk, rate, part, *args):
        folder = self.box / name
        folder.mkdir()
        self.draw(f"{name}-end", *args, "--film", str(folder), "--steps", str(WALKS / walk))
        frames = [Image.open(file).convert("RGB") for file in sorted(folder.glob("*.png"))]
        if part:
            box, size = part
            frames = [f.crop(box).resize(size, Image.Resampling.LANCZOS) for f in frames]
        frames[0].save(OUT / f"{name}.webp", save_all=True, append_images=frames[1:], duration=round(1000 / rate), loop=0,
                       quality=72, method=3)

    def steps(self, name, steps):
        to = self.box / f"{name}.json"
        to.write_text(steps, encoding="utf-8")
        return str(to)

    def home(self):
        save(self.draw("home", *LARGE, "--page", "/"), "home")

    def playlist(self):
        save(self.draw("playlist", *LARGE, "--page", LIST, "--right", "playing"), "playlist")

    def album(self):
        save(self.draw("album", *LARGE, "--page", ALBUM), "album")

    def lyrics(self):
        save(self.draw("lyrics", *LARGE, "--page", "/", "--cinema-lyrics", "--steps", str(WALKS / "lyrics.json")), "lyrics")

    def editor(self):
        steps = self.steps("editor", '[{"wait":300},{"point":[700,600]},{"wheel":3},{"wait":600},{"click":"theme-edit:umbrify"},{"wait":900},{"point":[700,690]},{"wait":300}]')
        save(self.draw("editor", *LARGE, "--page", "/themes", "--steps", steps), "editor")

    def extensions(self):
        on = [a for one in ("key-tempo", "sleep-timer", "queue-time") for a in ("--extension", one)]
        save(self.draw("extensions", *LARGE, "--page", "/extensions", *on), "extensions")

    def miniplayer(self):
        save(self.draw("miniplayer", *OWN, "--scale", "2", "--size", "680x800", "--page", "/miniplayer", "--steps",
                       str(WALKS / "miniplayer.json")), "miniplayer")

    def themes(self):
        names = ("umbrify", "sunset", "blossom", "deep-sea", "espresso", "phosphor")
        size = ["--size", "1280x800", "--page", ALBUM]
        save(grid([self.draw(f"theme-{n}", *size, "--theme", n) for n in names], 3, 24), "themes")

    def modes(self):
        shots = []
        for mode in MODES:
            steps = self.steps(f"mode-{mode}", '[{"wait":300},{"click":"theme-choice:Interface mode:%s"},{"wait":1200},'
                               '{"click":"library-item#3"},{"wait":1500},{"point":[700,790]},{"wait":700}]' % mode)
            shot = self.draw(f"mode-{mode}", "--theme", "umbrify/Night", "--heard", "--size", "1280x800", "--page",
                             "/themes", "--steps", steps)
            shots.append(titled(shot, MODES[mode]))
        save(grid(shots, 2, 24), "modes")

    def glass(self):
        """Songs on their way below the player."""
        steps = self.steps("glass", '[{"wait":300},{"click":"theme-choice:Interface mode:Glass"},{"wait":700},'
                           '{"click":"library-item#3"},{"wait":1500},{"point":[700,400]},{"wheel":1.5},{"wait":900},'
                           '{"point":[640,600]},{"wait":700}]')
        save(self.draw("glass", *LARGE, "--page", "/themes", "--right", "playing", "--steps", steps), "glass")

    def banner(self):
        """The icon, the name, and the window leaning out of the lower edge."""
        wide, high = 2560, 1280
        ground = Image.linear_gradient("L").resize((wide, high))
        picture = Image.composite(Image.new("RGB", (wide, high), "#2a1c52"), Image.new("RGB", (wide, high), "#08070c"), ground)
        glow = Image.new("RGB", (wide, high), 0)
        ImageDraw.Draw(glow).ellipse((380, 560, 2180, 1700), fill="#5b3fc4")
        picture = Image.blend(picture, Image.composite(glow, picture, glow.convert("L").filter(ImageFilter.GaussianBlur(220))), 0.7)
        svg = (ROOT / "assets/icon/umbrify.svg").read_text(encoding="utf-8")
        icon = Image.open(BytesIO(svg_to_bytes(svg_string=svg, width=230))).convert("RGBA")
        title, line = font("title-extrabold", 190), font("text-regular", 54)
        draw = ImageDraw.Draw(picture)
        name = "umbrify"
        left = (wide - 230 - 56 - draw.textlength(name, title)) / 2
        picture.paste(icon, (round(left), 92), icon)
        draw.text((left + 286, 207), name, "#ffffff", title, anchor="lm")
        draw.text((wide / 2, 392), "A light, native music client you can shape to your taste", "#cfc8e4", line, anchor="mm")
        shot = self.draw("banner", *OWN, "--scale", "2", "--size", "2560x1600", "--page", LIST, "--right", "playing")
        shot = shot.resize((2000, 1250), Image.Resampling.LANCZOS)
        mask = Image.new("L", shot.size, 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, *shot.size), 28, fill=255)
        shade = Image.new("L", picture.size, 0)
        ImageDraw.Draw(shade).rounded_rectangle((270, 500, 2290, 1800), 40, fill=190)
        picture.paste(Image.new("RGB", picture.size, 0), (0, 0), shade.filter(ImageFilter.GaussianBlur(46)))
        picture.paste(shot, (280, 490), mask)
        save(picture, "banner")

    def demo(self):
        self.film("demo", "demo.json", 20, None, *OWN, "--page", "/", "--size", "1200x780")

    def umbra(self):
        # The song and the buttons of the player. 30 frames a second: some of his movements take a tenth of a second.
        self.film("umbra", "umbra.json", 30, ((0, 1080, 1904, 1240), (1400, 118)), *OWN, "--page", "/",
                  "--scale", "2", "--size", "2480x1240")


def font(name, size):
    return ImageFont.truetype(str(ROOT / "assets" / "fonts" / f"figtree-{name}.ttf"), size)


def titled(picture, text):
    made = Image.new("RGB", (picture.width, picture.height + 84), "#0d0c11")
    made.paste(picture, (0, 84))
    ImageDraw.Draw(made).text((picture.width / 2, 42), text, "#ffffff", font("title-bold", 44), anchor="mm")
    return made


def grid(pictures, columns, gap):
    wide, high = pictures[0].size
    rows = -(-len(pictures) // columns)
    made = Image.new("RGB", (columns * (wide + gap) - gap, rows * (high + gap) - gap), "#0d0c11")
    for i, one in enumerate(pictures):
        made.paste(one, (i % columns * (wide + gap), i // columns * (high + gap)))
    return made.resize((2560, round(made.height * 2560 / made.width)), Image.Resampling.LANCZOS)


def save(picture, name):
    picture.save(OUT / f"{name}.webp", quality=88, method=6)


def main():
    names = [n for n in vars(Maker) if n not in ("draw", "film", "steps") and not n.startswith("_")]
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--lab", default=str(ROOT / "target/debug" / ("umbrify-lab.exe" if os.name == "nt" else "umbrify-lab")))
    ask.add_argument("--only", default=",".join(names))
    said = ask.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as box, ThreadPoolExecutor(3) as pool:
        maker = Maker(said.lab, box)
        list(pool.map(lambda n: getattr(maker, n)(), said.only.split(",")))
    large = []
    for file in sorted(OUT.iterdir()):
        size = file.stat().st_size / 1024
        print(f"{file.name:20} {size:8.0f} KB")
        if size > FILMS.get(file.stem, MOST):
            large.append(file.name)
    if large:
        raise SystemExit(f"too large: {', '.join(large)}")


if __name__ == "__main__":
    main()
