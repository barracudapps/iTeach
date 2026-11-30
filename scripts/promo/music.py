"""Musique originale (120 BPM, ré majeur) pour SoundCraft : script de commandes moteur."""
import json, os, sys
B=960; BAR=4*B; BARS=18
L=[]
def c(cmd,p): L.append(f"{cmd} {json.dumps(p)}")
c("event.tempo",{"bpm":120})
tracks=[("pad","subtractive_synth",{"osc1_wave":0,"osc2_wave":0,"osc2_detune":12,"cutoff":1300,"resonance":10,"filter_env_amount":10,"amp_attack":400,"amp_release":1500,"amp_sustain":85,"velocity":30,"level":-12}),
        ("bass","subtractive_synth",{"osc1_wave":1,"osc2_wave":2,"osc2_semitones":-12,"cutoff":550,"resonance":25,"filter_env_amount":40,"amp_attack":3,"amp_decay":250,"amp_sustain":55,"amp_release":120,"level":-11}),
        ("arp","subtractive_synth",{"osc1_wave":3,"osc2_wave":1,"osc2_semitones":12,"osc_mix":25,"cutoff":3200,"filter_env_amount":50,"filter_decay":150,"amp_attack":2,"amp_decay":180,"amp_sustain":0,"amp_release":160,"level":-14}),
        ("drums","drum_synth",{"level":-9,"kick_decay":380,"hat_decay":45,"cymbal_decay":1200})]
for n,ins,_ in tracks: c("track.new",{"kind":"instrument","instrument":ins,"name":n})
for i,(n,ins,p) in enumerate(tracks): c("mix.instrument",{"track":i+1,"plugin":ins,"params":p})
for i in range(4): c("midi.new_clip",{"track":i+1,"start":0,"length":48000*40})
NOTES=[]
def note(t,p,s,l,v=100): NOTES.append((t,p,s,l,v))
# D A Bm G  (I V vi IV)
prog=[(50,[62,66,69,74]),(45,[61,64,69,73]),(47,[62,66,71,74]),(43,[62,67,71,74])]
for bar in range(BARS):
    root,ch=prog[bar%4]
    if bar==BARS-1: root,ch=50,[62,66,69,74]
    s=bar*BAR
    full = 2<=bar<BARS-1
    # pad
    for p in ch[:3]: note("pad",p-12,s,BAR if bar<BARS-1 else 3*BAR,70 if full else 60)
    if bar==BARS-1:
        note("bass",root-12,s,3*BAR,100); note("drums",49,s,B,80); note("drums",36,s,B,120); continue
    # bass: 8ths from bar 2
    if bar>=2:
        for k in range(8):
            note("bass",root-12 if k%4 else root-12,s+k*B//2,B//2-30,105 if k%2==0 else 80)
    # arp: 8ths over chord tones, from bar 0 (soft) 
    pat=[0,1,2,3,2,1,2,3]
    for k in range(8):
        note("arp",ch[pat[k]]+12,s+k*B//2,B//2,(55 if bar<2 else 85) if k%2==0 else (45 if bar<2 else 70))
    if bar>=2:
        for k in range(4): note("drums",36,s+k*B,B//2,120 if k%2==0 else 100)
        if bar>=4:
            for k in (1,3): note("drums",38,s+k*B,B//2,95)
        for k in range(8): note("drums",42 if k%2==0 else 46 if k==7 else 42,s+k*B//2,B//4,45 if k%2 else 35)
    if bar in (2,10): note("drums",49,s,B,70)
    if bar==1:  # riser fill
        for k in range(8): note("drums",38,s+2*B+k*B//4,B//8,40+k*10)
ids = {"pad": 5, "bass": 6, "arp": 7, "drums": 8}  # identifiants des clips créés ci-dessus
for t, p, s, l, v in NOTES:
    L.append("midi.note_add " + json.dumps({"clip": ids[t], "pitch": p, "start_ticks": s, "length_ticks": l, "velocity": v}))
L += ['mix.insert {"track":1,"slot":0,"plugin":"plate_reverb","params":{"mix":45,"decay":4}}',
      'mix.insert {"track":3,"slot":0,"plugin":"mod_delay","params":{"time":375,"feedback":35,"mix":25}}',
      'mix.insert {"track":3,"slot":1,"plugin":"plate_reverb","params":{"mix":30,"decay":2.5}}',
      'mix.insert {"track":4,"slot":0,"plugin":"compressor","params":{"threshold":-18,"ratio":3}}']
open(os.path.join(os.environ["PROMO_WORK"], "music.sc"), "w").write("\n".join(L) + "\n")
