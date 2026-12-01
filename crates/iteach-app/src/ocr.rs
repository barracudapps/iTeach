//! Reconnaissance de texte (OCR) d'une photo, **hors ligne et sur l'appareil** :
//! tesseract.js (WebAssembly) et les modèles FR/NL/DE/EN sont embarqués dans
//! `assets/ocr`. La photo n'est jamais envoyée sur Internet ni enregistrée.
//!
//! Le sélecteur de fichier est créé en JavaScript, hors de l'arbre Dioxus :
//! Dioxus intercepte les `<input type=file>` qu'il gère pour ouvrir sa propre
//! boîte de dialogue, qui n'existe pas sur Android. Ici, c'est la WebView qui
//! ouvre le sélecteur du système (galerie ou appareil photo).

use dioxus::prelude::*;
use iteach_core::i18n::Lang;

/// Dossier des fichiers tesseract.js (copié tel quel par `dx`).
static OCR_DIR: Asset = asset!("/assets/ocr", AssetOptions::folder());

/// Code de langue Tesseract.
pub fn tess_lang(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "fra",
        Lang::Nl => "nld",
        Lang::De => "deu",
        Lang::En => "eng",
    }
}

/// Événement renvoyé par la lecture.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Photo choisie, lecture commencée.
    Started,
    /// Avancement entre 0 et 1.
    Progress(f64),
    Done(String),
    Error(String),
}

/// Branche le bouton `__BUTTON__` sur un sélecteur d'image natif ; chaque
/// photo choisie est réduite, lue par Tesseract (langue : `data-lang` du
/// bouton) et le résultat est renvoyé par `dioxus.send`. `__DATA__` : image
/// fournie directement (tests).
const JS: &str = r#"
(() => {
  const base = __BASE__.replace(/\/$/, '');
  const send = (o) => dioxus.send(o);
  const run = async (file, lang) => {
    send({ kind: 'started' });
    try {
      if (!window.Tesseract) {
        await new Promise((ok, ko) => {
          const s = document.createElement('script');
          s.src = base + '/tesseract.min.js';
          s.onload = ok; s.onerror = () => ko(new Error('script'));
          document.head.appendChild(s);
        });
      }
      // Photo de téléphone : réduite à 2400 px au plus, en niveaux de gris.
      const bmp = await createImageBitmap(file);
      const scale = Math.min(1, 2400 / Math.max(bmp.width, bmp.height));
      const c = document.createElement('canvas');
      c.width = Math.round(bmp.width * scale); c.height = Math.round(bmp.height * scale);
      const g = c.getContext('2d');
      g.filter = 'grayscale(1) contrast(1.2)';
      g.drawImage(bmp, 0, 0, c.width, c.height);
      // WebAssembly SIMD (plus rapide) si disponible.
      const simd = WebAssembly.validate(new Uint8Array([0,97,115,109,1,0,0,0,1,5,1,96,0,1,123,3,2,1,0,10,10,1,8,0,65,0,253,15,253,98,11]));
      // Fichiers lus ici puis passés au worker (URL blob, données) : sur
      // Android, les requêtes faites depuis un worker n'atteignent pas l'app.
      const get = async (name) => {
        const r = await fetch(base + '/' + name);
        if (!r.ok) throw new Error(name + ' ' + r.status);
        return r;
      };
      const blobUrl = async (name, fix = (t) => t) => URL.createObjectURL(new Blob([fix(await (await get(name)).text())], { type: 'application/javascript' }));
      window.__iteachOcr = window.__iteachOcr || {};
      const cache = window.__iteachOcr;
      // Correctif tesseract.js 7.0.0 : avec une langue fournie en données
      // ({ code, data }), `initialize` prend `data` au lieu de `code` comme nom.
      cache.worker = cache.worker || await blobUrl('worker.min.js', (t) =>
        t.replace('return"string"==typeof t?t:t.data})).join("+")', 'return"string"==typeof t?t:t.code})).join("+")'));
      cache.core = cache.core || await blobUrl(simd ? 'tesseract-core-simd-lstm.wasm.js' : 'tesseract-core-lstm.wasm.js');
      cache[lang] = cache[lang] || new Uint8Array(await (await get(lang + '.traineddata.bin')).arrayBuffer());
      const worker = await Tesseract.createWorker([{ code: lang, data: cache[lang].slice() }], 1, {
        workerPath: cache.worker,
        // « #….js » : tesseract.js traite comme un dossier un chemin qui ne finit pas par js.
        corePath: cache.core + '#core.js',
        cacheMethod: 'none',
        logger: (m) => { if (m.status === 'recognizing text') send({ kind: 'progress', p: m.progress }); },
      });
      const { data } = await worker.recognize(c);
      await worker.terminate();
      send({ kind: 'done', text: data.text || '' });
    } catch (e) {
      send({ kind: 'error', msg: String((e && e.message) || e) });
    }
  };
  if (__DATA__) {
    fetch(__DATA__).then((r) => r.blob()).then((b) => run(b, __TESTLANG__));
    return;
  }
  document.querySelectorAll('input[data-ocr]').forEach((e) => e.remove());
  const input = document.createElement('input');
  input.dataset.ocr = '1';
  input.type = 'file';
  input.accept = 'image/*';
  input.style.display = 'none';
  input.addEventListener('click', (e) => e.stopPropagation());
  input.addEventListener('change', () => {
    const f = input.files && input.files[0];
    const btn = document.getElementById(__BUTTON__);
    if (f) run(f, (btn && btn.dataset.lang) || 'fra');
    input.value = '';
  });
  document.body.appendChild(input);
  const bind = () => {
    const btn = document.getElementById(__BUTTON__);
    if (!btn) { setTimeout(bind, 100); return; }
    btn.addEventListener('click', (e) => { e.preventDefault(); input.click(); });
  };
  bind();
})();
"#;

/// Branche le bouton `button_id` et appelle `on_event` à chaque étape, tant
/// que le composant est affiché. `test_image` : data URL lue directement.
pub async fn watch(
    button_id: &str,
    test_image: Option<(String, Lang)>,
    mut on_event: impl FnMut(Event),
) {
    let (data, test_lang) = match &test_image {
        Some((d, l)) => (js_str(d), js_str(tess_lang(*l))),
        None => ("null".to_string(), "null".to_string()),
    };
    let js = JS
        .replace("__BASE__", &js_str(&OCR_DIR.to_string()))
        .replace("__BUTTON__", &js_str(button_id))
        .replace("__DATA__", &data)
        .replace("__TESTLANG__", &test_lang);
    let mut ev = document::eval(&js);
    loop {
        let v: serde_json::Value = match ev.recv().await {
            Ok(v) => v,
            Err(_) => return,
        };
        on_event(match v["kind"].as_str() {
            Some("started") => Event::Started,
            Some("progress") => Event::Progress(v["p"].as_f64().unwrap_or(0.0)),
            Some("done") => Event::Done(v["text"].as_str().unwrap_or("").to_string()),
            _ => Event::Error(v["msg"].as_str().unwrap_or("error").to_string()),
        });
    }
}

/// Chaîne littérale JavaScript (JSON) sûre.
fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}
