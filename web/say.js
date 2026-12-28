// The texts of the page before the program runs, in the languages of the
// program (the language of the browser; the program has its own setting).
const TEXTS = {
  en: {
    download: "Downloading ShokujoDX…",
    newer: "Downloading the new version…",
    start: "Starting…",
    startNewer: "Starting the new version…",
    failed: "ShokujoDX did not start in this browser.",
    note:
      "The web version. The first visit downloads about {} MB; then the browser keeps it, and it works offline. " +
      "Your files stay on this device: the page sends them nowhere. " +
      "On a phone or a tablet, \"Add to Home Screen\" makes it an app.",
  },
  de: {
    download: "ShokujoDX wird geladen…",
    newer: "Die neue Version wird geladen…",
    start: "Wird gestartet…",
    startNewer: "Die neue Version wird gestartet…",
    failed: "ShokujoDX ist in diesem Browser nicht gestartet.",
    note:
      "Die Web-Version. Beim ersten Besuch werden etwa {} MB geladen; danach behält der Browser sie, und sie läuft offline. " +
      "Ihre Dateien bleiben auf diesem Gerät: Die Seite sendet sie nirgendwohin. " +
      "Auf einem Telefon oder Tablet wird sie mit „Zum Home-Bildschirm“ zur App.",
  },
  es: {
    download: "Descargando ShokujoDX…",
    newer: "Descargando la nueva versión…",
    start: "Iniciando…",
    startNewer: "Iniciando la nueva versión…",
    failed: "ShokujoDX no se inició en este navegador.",
    note:
      "La versión web. La primera visita descarga unos {} MB; después el navegador los guarda y funciona sin conexión. " +
      "Sus archivos se quedan en este dispositivo: la página no los envía a ningún sitio. " +
      "En un teléfono o una tableta, «Añadir a pantalla de inicio» la convierte en una aplicación.",
  },
  ja: {
    download: "ShokujoDX をダウンロードしています…",
    newer: "新しいバージョンをダウンロードしています…",
    start: "起動しています…",
    startNewer: "新しいバージョンを起動しています…",
    failed: "このブラウザーでは ShokujoDX を起動できませんでした。",
    note:
      "Web 版です。初回は約 {} MB をダウンロードします。その後はブラウザーに保存され、オフラインでも動きます。" +
      "ファイルはこの端末に残り、どこにも送信されません。" +
      "スマートフォンやタブレットでは「ホーム画面に追加」でアプリになります。",
  },
};
const lang = (navigator.languages ?? [navigator.language])
  .map((l) => l.slice(0, 2).toLowerCase())
  .find((l) => l in TEXTS);
export const say = (key) => TEXTS[lang ?? "en"][key];
