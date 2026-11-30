"""Génère les scènes AniCraft de la vidéo promo iTeach (16:9 et 9:16)."""
import json, os, subprocess, sys

WORK = os.environ["PROMO_WORK"]
IMG = os.path.join(WORK, "img")
OUT = os.path.join(WORK, "scenes")
os.makedirs(OUT, exist_ok=True)
FPS = 30
BG = "#0f1218"; FG = "#f2f4f8"; SUB = "#9aa4b8"; ACC = "#6d8fff"
FONT = "Avenir Next"

_measure = {}
PROBE = os.path.join(OUT, "_probe.anicraft")
if not os.path.exists(PROBE):
    subprocess.run(["anicraft-cli", "new", "--out", PROBE, "--width", "1920", "--height", "1920"], check=True, capture_output=True)


def text_h(text, size, width, bold):
    key = (text, size, width, bold)
    if key not in _measure:
        r = subprocess.run(["anicraft-cli", "exec", PROBE, "text.create", json.dumps(
            dict(text=text, x=0, y=0, width=width, size=size, bold=bold, font=FONT, align="center"))],
            check=True, capture_output=True, text=True)
        _measure[key] = json.loads(r.stdout)["height"]
    return _measure[key]


def img_size(name):
    r = subprocess.run(["magick", "identify", "-format", "%w %h", os.path.join(IMG, name)], capture_output=True, text=True, check=True)
    return tuple(int(v) for v in r.stdout.split())


class Scene:
    def __init__(self, name, w, h, frames):
        self.name, self.w, self.h, self.n = name, w, h, frames
        self.cmds = [{"cmd": "doc.set_stage", "params": {"background": BG}}]

    def _anim(self, keys, eases):
        c = self.cmds
        c.append({"cmd": "timeline.create_motion_tween", "params": {"frame": 0}})
        c.append({"cmd": "timeline.resize_span", "params": {"frames": self.n, "frame": 0, "scale_keys": False}})
        for prop, f, v in keys:
            c.append({"cmd": "motion.set_key", "params": {"property": prop, "value": v, "frame": f}})
        for f, e in eases:
            c.append({"cmd": "motion.set_ease", "params": {"easing": e, "frame": f}})

    def image(self, name, x, y, appear=0, dur=16, dx=0, dy=60, alpha=100, drift=(0, 0), ease="CubicOut"):
        """Image (coin haut-gauche en x, y) qui entre en fondu + glissement, puis dérive lentement."""
        self.cmds.append({"cmd": "timeline.goto", "params": {"frame": 0}})
        self.cmds.append({"cmd": "file.import", "params": {"path": os.path.join(IMG, name), "x": x, "y": y}})
        self._enter(x, y, appear, dur, dx, dy, alpha, drift, ease)

    def text(self, text, x, y, width, size, color=FG, bold=False, align="center", appear=0, dur=14,
             dx=0, dy=40, drift=(0, 0), ease="CubicOut", fade_to=None):
        self.cmds.append({"cmd": "timeline.goto", "params": {"frame": 0}})
        self.cmds.append({"cmd": "layer.new", "params": {"name": text[:20]}})
        self.cmds.append({"cmd": "text.create", "params": dict(text=text, x=x, y=y, width=width, size=size, bold=bold,
                                                                color=color, align=align, font=FONT)})
        self._enter(x, y, appear, dur, dx, dy, 100, drift, ease, fade_to)

    def _enter(self, x, y, appear, dur, dx, dy, alpha, drift, ease, fade_to=None):
        end = appear + dur
        last = self.n - 1
        keys = [("alpha", 0, 0), ("x", 0, x + dx), ("y", 0, y + dy)]
        if appear > 0:
            keys += [("alpha", appear, 0), ("x", appear, x + dx), ("y", appear, y + dy)]
        keys += [("alpha", end, alpha), ("x", end, x), ("y", end, y)]
        if drift != (0, 0):
            keys += [("x", last, x + drift[0]), ("y", last, y + drift[1])]
        eases = [(appear + 1, ease)]
        if fade_to:
            f0, a = fade_to
            keys += [("alpha", f0, alpha), ("alpha", f0 + 10, a)]
        self._anim(keys, eases)

    def save(self, fmt):
        path = os.path.join(OUT, f"{fmt}_{self.name}.anicraft")
        if os.path.exists(path):
            os.remove(path)
        subprocess.run(["anicraft-cli", "new", "--out", path, "--width", str(self.w), "--height", str(self.h), "--fps", str(FPS)],
                       check=True, capture_output=True)
        js = path.replace(".anicraft", ".json")
        json.dump(self.cmds, open(js, "w"), ensure_ascii=False, indent=1)
        r = subprocess.run(["anicraft-cli", "run", path, js, "--save", path, "--in-place"], capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"{path}: {r.stderr[-2000:]}")
        return path


def glow(s, x, y, drift=(160, 0)):
    s.image("glow.png", x, y, appear=0, dur=20, dy=0, alpha=100, drift=drift, ease="Linear")


def stack(s, items, top, gap, appear0=0, step=8):
    """items: (text, size, color, bold). Empile des textes centrés."""
    y = top
    for i, (t, size, color, bold) in enumerate(items):
        s.text(t, 0 if s.w else 0, y, s.w, size, color, bold, appear=appear0 + i * step)
        y += text_h(t, size, s.w, bold) + gap
    return y


FEATURES = [
    ("dashboard", "Votre journée\nen un coup d'œil", "Cours, devoirs à venir et trajets entre vos écoles."),
    ("attendance", "Les présences\nen quelques touches", "Appel par cours ou par demi-jour, seuils d'absence de votre Communauté."),
    ("rubric", "Des évaluations\nplus claires", "Grilles critériées, moyennes et critère le plus faible de la classe."),
    ("journal", "Le journal de classe\ntoujours à jour", "Cours à noter, devoirs et cahier de matières prêt à imprimer."),
    ("live", "Animez\nvotre classe", "Quiz en direct sans compte élève, tirage au sort, groupes, minuteur."),
]
NEW = ["Temps de travail : vos heures réelles, chaque semaine",
       "Dossier pour le remplaçant, prêt en un clic",
       "Observations et fiche pour le conseil de classe"]
NEW_V = ["Temps de travail :\nvos heures réelles",
         "Dossier pour le remplaçant,\nprêt en un clic",
         "Observations et fiche\npour le conseil de classe"]


def build(fmt):
    W, H = (1920, 1080) if fmt == "h" else (1080, 1920)
    V = fmt == "v"
    scenes = []

    # 1. Accroche (4 s)
    s = Scene("01_hook", W, H, 120)
    glow(s, (W - 1000) // 2, (H - 1000) // 2, (0, 0))
    lines = ["Corriger le soir.", "Préparer le week-end.", "Encoder pendant les vacances."] if not V else \
            ["Corriger\nle soir.", "Préparer\nle week-end.", "Encoder pendant\nles vacances."]
    size = 76 if not V else 80
    q = "Et si on vous rendait\ndu temps ?"
    qsize = 84 if not V else 88
    hs = [text_h(t, size, W, True) for t in lines]
    gap = 22 if not V else 48
    block = sum(hs) + gap * (len(lines) - 1)
    y = (H - block) // 2 - (60 if not V else 120)
    for i, t in enumerate(lines):
        s.text(t, 0, y, W, size, FG, True, appear=i * 16, fade_to=(64, 18))
        y += hs[i] + gap
    qh = text_h(q, qsize, W, True)
    s.text(q, 0, y + (50 if not V else 80) - 20, W, qsize, ACC, True, appear=70, dur=16, dy=50)
    scenes.append(s)

    # 2. Logo (3 s)
    s = Scene("02_logo", W, H, 90)
    glow(s, (W - 1000) // 2, (H - 1000) // 2 - 60, (0, 0))
    iw = 280
    top = (H - (iw + 40 + 150 + 30 + 60)) // 2
    s.image("icon280.png", (W - iw) // 2, top, appear=0, dur=18, dy=80, ease="BackOut")
    y = top + iw + 30
    s.text("iTeach", 0, y, W, 140, FG, True, appear=6, dy=40)
    y += text_h("iTeach", 140, W, True) + 6
    for i, c in enumerate("kyr"):
        s.image(f"flag_{c}.png", (W - 360) // 2 + i * 120, y, appear=14 + i * 4, dur=10, dy=0, dx=-40)
    y += 40
    tag = "L'assistant des enseignants\nen Belgique" if V else "L'assistant des enseignants en Belgique"
    s.text(tag, 0, y, W, 46 if not V else 54, SUB, False, appear=22)
    scenes.append(s)

    # 3-7. Fonctionnalités (3,5 s chacune)
    for i, (key, title, sub) in enumerate(FEATURES):
        s = Scene(f"{3 + i:02d}_{key}", W, H, 105)
        if not V:
            glow(s, 900, 40, (-140, 0))
            tw = 600
            th = text_h(title, 64, tw, True); sh = text_h(sub, 32, tw, False)
            top = (H - (th + 28 + sh)) // 2
            s.image("bar.png", 110, top - 34, appear=0, dur=10, dy=0, dx=-30)
            s.text(title, 110, top, tw, 64, FG, True, align="left", appear=2, dy=0, dx=-50)
            s.text(sub, 110, top + th + 28, tw - 40, 32, SUB, False, align="left", appear=8, dy=0, dx=-50)
            s.image(f"d_{key}.png", 760, 150, appear=4, dur=18, dy=140, drift=(0, -18))
            s.image(f"p300_{key}.png", 1490, 420, appear=12, dur=18, dy=220, drift=(0, -30))
        else:
            glow(s, 40, 700, (0, -120))
            th = text_h(title, 72, 960, True); sh = text_h(sub, 38, 900, False)
            top = 150
            s.text(title, 60, top, 960, 72, FG, True, appear=0, dy=40)
            s.text(sub, 90, top + th + 24, 900, 38, SUB, False, appear=6, dy=40)
            pw, ph = img_size(f"p640_{key}.png")
            py = top + th + 24 + sh + 60
            s.image(f"p640_{key}.png", (W - pw) // 2, py, appear=4, dur=18, dy=260, drift=(0, -40))
        scenes.append(s)

    # 8. Nouveautés (4 s)
    s = Scene("08_new", W, H, 120)
    glow(s, (W - 1000) // 2, (H - 1000) // 2, (120, 0))
    items = NEW if not V else NEW_V
    cw = 1100 if not V else 940
    ch = 104 if not V else 150
    total = 64 + 50 + 3 * ch + 2 * 26
    top = (H - total) // 2 - (0 if not V else 60)
    s.image("badge.png", (W - 440) // 2, top, appear=0, dur=12, dy=30, ease="BackOut")
    s.text("Nouveau dans iTeach 0.9", (W - 440) // 2, top + 11, 440, 30, "#ffffff", True, appear=0, dur=12, dy=30)
    y = top + 64 + 50
    for k, t in enumerate(items):
        a = 16 + k * 14
        x0 = (W - cw) // 2
        if V:
            s.image("card940.png", x0, y, appear=a, dur=14, dy=0, dx=80)
        else:
            s.image(f"card{cw}.png", x0, y, appear=a, dur=14, dy=0, dx=80)
        s.image("dot.png", x0 + 36, y + ch // 2 - 13, appear=a + 2, dur=12, dy=0, dx=80)
        size = 34 if not V else 36
        th = text_h(t, size, cw - 120, False)
        s.text(t, x0 + 86, y + (ch - th) // 2, cw - 120, size, FG, False, align="left", appear=a + 2, dur=14, dy=0, dx=80)
        y += ch + 26
    scenes.append(s)

    # 9. Vie privée (3 s)
    s = Scene("09_privacy", W, H, 90)
    glow(s, (W - 1000) // 2, (H - 1000) // 2, (0, -80))
    t1 = "Vos données restent\nsur votre appareil."
    t2 = "Pas de compte · pas de serveur iTeach · pas de télémétrie" if not V else \
         "Pas de compte\npas de serveur iTeach\npas de télémétrie"
    s1, s2 = (76, 38) if not V else (80, 44)
    h1 = text_h(t1, s1, W, True); h2 = text_h(t2, s2, W, False)
    top = (H - (190 + 50 + h1 + 30 + h2)) // 2
    s.image("lock.png", (W - 160) // 2, top, appear=0, dur=16, dy=60, ease="BackOut")
    s.text(t1, 0, top + 240, W, s1, FG, True, appear=6)
    s.text(t2, 0, top + 240 + h1 + 30, W, s2, SUB, False, appear=14)
    scenes.append(s)

    # 10. Appel à l'action (4,5 s)
    s = Scene("10_cta", W, H, 135)
    glow(s, (W - 1000) // 2, (H - 1000) // 2 - 80, (0, 0))
    iw = 200
    lines = [("iTeach", 120, FG, True), ("Gratuit et open source", 44, ACC, True)]
    h_t = text_h("iTeach", 120, W, True)
    total = iw + 24 + h_t + 10 + 60 + 50 + 60 + 20 + 60 + 60 + 50
    top = (H - total) // 2
    s.image("icon200.png", (W - iw) // 2, top, appear=0, dur=16, dy=60, ease="BackOut")
    y = top + iw + 24
    s.text("iTeach", 0, y, W, 120, FG, True, appear=4)
    y += h_t + 10
    s.text("Gratuit et open source", 0, y, W, 44, ACC, True, appear=10)
    y += 60 + 40
    chips = [("chip520.png", 520, "FR · NL · DE · EN"), ("chip600.png", 600, "Windows · macOS · Linux · Android")]
    if not V:
        xs = [(W - 520 - 600 - 24) // 2, (W - 520 - 600 - 24) // 2 + 544]
        for k, (img, cwid, t) in enumerate(chips):
            s.image(img, xs[k], y, appear=18 + k * 6, dur=12, dy=30)
            s.text(t, xs[k], y + 12, cwid, 28, FG, False, appear=18 + k * 6, dur=12, dy=30)
        y += 60 + 60
    else:
        for k, (img, cwid, t) in enumerate(chips):
            x = (W - cwid) // 2
            s.image(img, x, y, appear=18 + k * 6, dur=12, dy=30)
            s.text(t, x, y + 12, cwid, 28, FG, False, appear=18 + k * 6, dur=12, dy=30)
            y += 60 + 20
        y += 40
    s.text("github.com/barracudapps/iTeach", 0, y, W, 40 if not V else 42, SUB, True, appear=32)
    scenes.append(s)

    paths = []
    for sc in scenes:
        paths.append((sc.save(fmt), sc.n))
        print(fmt, sc.name, sc.n, file=sys.stderr)
    return paths


if __name__ == "__main__":
    fmts = sys.argv[1:] or ["h", "v"]
    for f in fmts:
        build(f)
