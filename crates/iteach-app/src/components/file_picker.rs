//! Choix de fichiers qui fonctionne aussi sur Android.
//!
//! Dioxus intercepte les `<input type=file>` qu'il gère pour ouvrir sa propre
//! boîte de dialogue (bureau uniquement) : sur Android, rien ne s'ouvre. Ici,
//! le champ est créé en JavaScript hors de l'arbre Dioxus ; c'est la WebView
//! qui ouvre le sélecteur du système, puis le contenu des fichiers est renvoyé
//! à Rust (base64). Sur ordinateur, la boîte de dialogue de Dioxus est
//! conservée (comportement inchangé).

#[cfg(not(feature = "desktop"))]
use base64::Engine;
use dioxus::prelude::*;

/// Fichier choisi : nom et contenu.
#[derive(Clone, Debug, PartialEq)]
pub struct PickedFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[cfg(not(feature = "desktop"))]
const JS: &str = r#"
(() => {
  const id = __ID__;
  document.querySelectorAll('input[data-picker="' + id + '"]').forEach((e) => e.remove());
  const input = document.createElement('input');
  input.type = 'file';
  input.dataset.picker = id;
  if (__ACCEPT__) input.accept = __ACCEPT__;
  input.multiple = __MULTIPLE__;
  input.style.display = 'none';
  input.addEventListener('click', (e) => e.stopPropagation());
  input.addEventListener('change', async () => {
    const files = [];
    for (const f of input.files || []) {
      const url = await new Promise((ok, ko) => {
        const r = new FileReader();
        r.onload = () => ok(r.result);
        r.onerror = () => ko(r.error);
        r.readAsDataURL(f);
      });
      files.push({ name: f.name, b64: String(url).split(',')[1] || '' });
    }
    input.value = '';
    if (files.length) dioxus.send(files);
  });
  document.body.appendChild(input);
  const bind = () => {
    const el = document.getElementById(id);
    if (!el) { setTimeout(bind, 100); return; }
    el.addEventListener('click', (e) => { e.preventDefault(); input.click(); });
  };
  bind();
})();
"#;

/// Bouton (contenu libre) qui ouvre le sélecteur de fichiers du système.
/// `id` doit être unique dans la page.
#[component]
pub fn FilePicker(
    id: String,
    #[props(default)] accept: String,
    #[props(default)] multiple: bool,
    #[props(default = "btn".to_string())] class: String,
    onfiles: EventHandler<Vec<PickedFile>>,
    children: Element,
) -> Element {
    #[cfg(feature = "desktop")]
    {
        let _ = &id;
        let on_change = move |evt: FormEvent| async move {
            let mut files = vec![];
            for f in evt.files() {
                if let Ok(bytes) = f.read_bytes().await {
                    files.push(PickedFile {
                        name: f.name(),
                        bytes: bytes.to_vec(),
                    });
                }
            }
            if !files.is_empty() {
                onfiles.call(files);
            }
        };
        rsx! {
            label { class: "{class}",
                {children}
                input { r#type: "file", accept: "{accept}", multiple, class: "hidden-file", onchange: on_change }
            }
        }
    }
    #[cfg(not(feature = "desktop"))]
    {
        let js_id = id.clone();
        let js_accept = accept.clone();
        use_future(move || {
            let (id, accept) = (js_id.clone(), js_accept.clone());
            async move {
                let js = JS
                    .replace("__ID__", &js_str(&id))
                    .replace("__ACCEPT__", &js_str(&accept))
                    .replace("__MULTIPLE__", if multiple { "true" } else { "false" });
                let mut ev = document::eval(&js);
                while let Ok(v) = ev.recv::<serde_json::Value>().await {
                    let files: Vec<PickedFile> = v
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|f| {
                            let bytes = base64::engine::general_purpose::STANDARD
                                .decode(f["b64"].as_str()?)
                                .ok()?;
                            Some(PickedFile {
                                name: f["name"].as_str().unwrap_or("fichier").to_string(),
                                bytes,
                            })
                        })
                        .collect();
                    if !files.is_empty() {
                        onfiles.call(files);
                    }
                }
            }
        });
        rsx! {
            button { id: "{id}", r#type: "button", class: "{class}", {children} }
        }
    }
}

#[cfg(not(feature = "desktop"))]
fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}
