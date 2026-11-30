"""Montage FilmCraft des scènes (16:9 et 9:16) : scripts JSONL pour `filmcraft-cli run`."""
import json, glob, sys, os
S = os.environ["PROMO_WORK"]
for fmt, (w, h), tag in [("h", (1920, 1080), "16x9"), ("v", (1080, 1920), "9x16")]:
    clips = sorted(glob.glob(f"{S}/clips/{fmt}_*.mp4"))
    L = [("file.newProject", {"name": f"iTeach promo {tag}"}),
         ("file.import", {"paths": clips + [f"{S}/music.wav"]}),
         ("file.newSequence", {"name": f"Promo {tag}", "width": w, "height": h, "fps": 30, "video": 2, "audio": 2}),
         ("timeline.place", {"items": list(range(1, 11)), "track": "V1", "seconds": 0, "insert": False, "audio": False}),
         ("timeline.place", {"item": 11, "track": "A1", "seconds": 0, "insert": False, "duration": {"seconds": 36}}),
         ("sequence.applyVideoTransition", {"clip": 17, "edge": "in", "frames": 10, "effect": "cross_dissolve"})]
    L += [("sequence.applyVideoTransition", {"clip": c, "edge": "in", "frames": 8, "effect": "cross_dissolve", "align": "center"}) for c in range(19, 27)]
    L += [("sequence.applyVideoTransition", {"clip": 26, "edge": "out", "frames": 20, "effect": "cross_dissolve"}),
          ("file.saveAs", {"path": f"{S}/film/iteach-promo-{tag}.fcraft"}),
          ("file.exportMedia", {"path": f"{S}/out/iteach-promo-{tag}.mp4", "format": "h264", "bitrateMode": "crf", "crf": 20,
                                "h264Profile": "high", "loudnessLufs": -16, "wait": True})]
    open(f"{S}/film/{fmt}.jsonl", "w").write("\n".join(json.dumps({"id": i, "params": p}) for i, p in L) + "\n")
