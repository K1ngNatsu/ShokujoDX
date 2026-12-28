---
id: files-and-output
title: Dateien und Ausgabe
group: production
keywords: öffnen, speichern, projekt, embproj, sicherung, wiederherstellen, absturz, importieren, exportieren, maschinendatei, format, dst, pes, vp3, usb, stick, senden, e-mail, zip, design ausgeben, arbeitsblatt, freigabeblatt, pdf, drucken, bild, png, svg, csv, barcode, garnfarbdateien, inf, edr, col, stapel, warteschlange, exporte, vorschaubild, symbol, explorer, finder
---
# Dateien und Ausgabe

## Projekte und Maschinendateien

- Ein **Projekt** (`.embproj`) behält alle Objekte und Einstellungen.
  **Datei > Speichern** ([Strg+S](key:Save)) speichert es; **Speichern unter**
  speichert es mit einem neuen Namen.
- Eine **Maschinendatei** (DST, PES, VP3 und andere) hat nur die Stiche,
  die Farben (in den meisten Formaten) und die Maschinenfunktionen.
  Behalten Sie das Projekt, um Änderungen zu machen.
- **Datei > Öffnen** öffnet ein Projekt, oder eine Maschinendatei als
  Stichobjekte. Das Programm liest etwa 40 Maschinenformate; siehe
  [Dateiformate](file-formats).
- **Datei > Zuletzt verwendete Designs** öffnet ein Design, das Sie schon
  benutzt haben.
- **Datei > Schließen** und **Alle schließen** schließen Designs. Das
  Programm fragt zuerst bei jedem Design mit Änderungen.

## Sicherungen

Das Programm speichert alle 2 Minuten eine Sicherung jedes Designs mit
Änderungen (**Optionen > Automatische Sicherung**). Wenn das Programm
stoppt, zeigt das Fenster **Designs wiederherstellen** die Sicherungen
beim nächsten Start. Ein Absturzbericht kommt in den Ordner `crashes` der
Einstellungen; **Hilfe > Info** zeigt, wo er ist.

## Offene Tabs und ein Programm

Wenn Sie das Programm beenden, behält es die offenen Designs mit ihren
nicht gespeicherten Änderungen und fragt nichts. Beim nächsten Start
öffnen sich die Tabs wieder, mit demselben Tab vorne und derselben
Ansicht (**Optionen > Offene Tabs**). Zwei Designs nebeneinander kommen
nebeneinander zurück. Nach einem Absturz zeigt das
Fenster **Designs wiederherstellen** die Sicherungen wie bisher.

Eine Datei, die Sie öffnen, während das Programm läuft (Doppelklick,
**Öffnen mit**, die Befehlszeile), öffnet sich in einem neuen Tab dieses
Programms, und das Programm kommt nach vorne (**Optionen > Dateien**).
Um ein zweites Programm zu starten, starten Sie es mit `--new-window`.

## Eine Maschinendatei exportieren

**Ausgabe > Exportieren** ([Strg+E](key:Export), oder Datei > Maschinendatei
exportieren) schreibt die Stiche für die Maschine. Das Fenster zeigt das
**Format** (das Format der Maschine ist der Standard), den Rahmen, die
Größe, die Stiche, Farben, Fadenschnitte und Stopps, die Farbvariante und
die Stickzeit.

| Format | Maschinen |
|---|---|
| DST | Tajima, die meisten Mehrnadelmaschinen |
| VP3 | Husqvarna Viking, Pfaff |
| PES | Brother, Babylock |
| PEC | Brother (der Maschinenteil von PES) |
| EXP | Melco, Bernina |
| JEF | Janome |
| XXX | Singer |
| TBF | Tajima, mit Nadeln und Farben |
| TAP | Happy |
| U01 | Barudan, mit der Langsam-Funktion |
| HUS | Husqvarna Viking (ein Test) |
| SEW | Janome (ein Test) |

![Das Fenster Maschinendatei exportieren](to-machine-export)

## Auf USB senden

- **Ausgabe > Auf USB senden** schreibt das Design im Format der Maschine
  auf den USB-Stick der Maschine und liest es zur Prüfung zurück. Wählen
  Sie beim ersten Mal den Stick und den Ordner.
- **Ausgabe > Auf anderen Stick senden** wählt den Stick und den Ordner
  neu. Das Programm behält sie für jede Maschine.

## Per E-Mail senden

**Ausgabe > Per E-Mail senden** legt die Maschinendatei, das Projekt und
ein Bild in eine ZIP-Datei neben dem Design und öffnet das Mailprogramm.
Hängen Sie die ZIP-Datei an die Nachricht an.

## Design ausgeben

**Ausgabe > Design ausgeben** macht alle Dateien der Produktion in einem
Schritt, in einem Ordner:

- die **Maschinendateien** (ein oder mehr Formate) und die Projektdatei;
  ein Design in Einspannungen bekommt eine Maschinendatei für jede
  Einspannung (name_1, name_2, …);
- das **Produktions-Arbeitsblatt** und das **Freigabeblatt** (PDF), mit
  einem **Barcode auf dem Arbeitsblatt**, wenn Sie einen wollen, und der
  **Papier**-Größe;
- das **Farbvariantenblatt** (PDF): ein Bild und die Garne jeder
  Farbvariante;
- die **Farbfilme** (PDF): ein Bild für jedes Garn, in der Stickfolge. Das
  Garn des Bildes hat seine Farbe, die anderen Stiche sind blass;
- das **Designbild** (PNG, mit der 3D-Garnansicht, wenn Sie wollen) und
  (SVG);
- die **Designeigenschaften** (CSV);
- **Garnfarbdateien** (INF, EDR, COL) für DST und die anderen Formate
  ohne Farben;
- die **Strassvorlage** (SVG, PDF), für ein Design mit Steinen.

Drei Schaltflächen oben wählen die Dateien: **Für meine Maschine** (die
Maschinendateien und die Projektdatei), **Für die Werkstatt** (dazu das
Arbeitsblatt und ein Bild) und **Für den Kunden** (dazu das Freigabeblatt
und ein Bild). **Details** hat alle Dateien einzeln. Das Programm behält
Ihre Wahl für das nächste Mal. Die Arbeit kommt in die Warteschlange; der
Bereich **Exporte** zeigt sie, damit Sie weiterarbeiten können. Siehe
[Anleitung: Ausgabe für die Produktion](tutorial-output).

### Dateinamen und gespeicherte Profile

- **Details** stellt auch die Namen ein: **Text vor den Namen** und eine
  **Laufende Nummer** nach dem Namen oder an seiner Stelle. Das Programm
  zählt weiter und überspringt die Nummern der Dateien, die im Ordner sind.
  Die Projektdatei behält ihren eigenen Namen.
- **Profil** oben behält die Einstellungen des Fensters unter einem Namen,
  zum Beispiel eines für jede Maschine. **Speichern unter** macht ein
  Profil; es behält die Dateien, die Namen und den Ordner. Ein "*" zeigt,
  dass die Einstellungen anders sind als das Profil.
- **Ausgabe > Jetzt ausgeben** macht die Dateien noch einmal ohne Fenster,
  im Ordner des Profils oder der letzten Ausgabe.
  Das Design bleibt in seiner eigenen Datei, und der Ordner bekommt eine
  Kopie davon.

### Ein Teil des Designs

**Design** im Fenster Design ausgeben und in **Maschinendatei exportieren**
wählt **Ausgewählte Objekte**, **Nur die Stickerei** oder **Nur die
Strasssteine**, zum Beispiel um einen Namen noch einmal zu sticken. Der
Teil stickt an seiner Stelle im Rahmen. Für einen Teil wird die Projektdatei
nicht geschrieben.

## Das Arbeitsblatt und das Freigabeblatt

**Ausgabe > Druckvorschau** zeigt das **Produktions-Arbeitsblatt** und das
**Freigabeblatt**, Seite für Seite. **Notizen für die Arbeitsblätter**
fügt Text hinzu, zum Beispiel den Auftrag, den Kunden, den Stoff und die
Nadel. **PDF speichern** schreibt die Blätter; zum Drucken drucken Sie
das PDF aus einem PDF-Programm.

Die Schaltflächen oben zeigen zwei weitere Blätter: das
**Farbvariantenblatt** und die **Farbfilme**. Eine Farbvariante wird gedruckt, wenn **Auf den Blättern**
für sie im Garnfenster gesetzt ist.

Das Arbeitsblatt hat die Größe, die Stiche, die Stickzeit, den Rahmen und
die Stelle des Designs, jede Farbe und jeden Stopp, den Stoff, das
Stickvlies und das Deckvlies, ein Bild und die Arbeitsreihenfolge für
Strasssteine.

Wenn das Design ein Produkt hat (**Ausgabe > Produkt**), hat das
Freigabeblatt eine zweite Seite mit dem Design auf dem Produkt: eine
Seite, oder die Vorderseite über der Rückseite, wenn **Beide Seiten im
Bild** gesetzt ist. Für ein Freigabeblatt ohne Produktseite schalten Sie
**Mit dem Produkt** in der Designausgabe aus.

![Die Produktseite des Freigabeblatts](quote-approval)

## Ihre Firma auf den Blättern

**Ausgabe > Blatteinstellungen** hat die Einstellungen für alle Blätter
aller Designs:

- **Firma**, **Adresse** und **Logo**: Sie stehen oben auf dem
  Arbeitsblatt, dem Freigabeblatt und dem Angebot. Das Einspannblatt, die
  Vorlagen, das Diagramm und der Katalog haben den Namen der Firma im
  oberen Rand.
- **Bedingungen**: auf dem Freigabeblatt und dem Angebot, über den Linien
  zum Unterschreiben.
- **Papier**: Letter oder A4.
- **Details**: die Teile, die gedruckt werden (zum Beispiel ohne **Preis**
  oder ohne **Dateien**), **Alle Farbvarianten** und der **Barcode-Text**.
  Der Barcode-Text kann Felder haben, zum Beispiel `{order}/{customer}`;
  der Pfeil daneben fügt sie hinzu. Ist er leer, hat der Barcode die
  Auftragsnummer, sonst den Dateinamen.

### Dateien eines anderen Designs

Das Programm überschreibt die Dateien eines anderen Designs nicht.
**Design ausgeben**, **Jetzt ausgeben** und **Einspannungen ausgeben**
fragen zuerst: Geben Sie einen anderen Namen, oder erlauben Sie, die
Dateien zu ersetzen. Ein Teil und die **Stapelausgabe** nehmen einen
freien Namen, zum Beispiel „rose part 2“ oder „rose (2)“. Das Programm
merkt sich, welche Dateien es für jedes Design geschrieben hat, auch nach
einem neuen Start. Eine Datei, die ein anderes Programm danach geändert
hat, gehört nicht dazu.

## Stapelausgabe

**Ausgabe > Stapelausgabe** macht die Dateien von Design ausgeben für
viele Projekt- und Maschinendateien auf einmal. Die Designbibliothek kann
die ausgewählten Designs auch ausgeben.

## Andere Dateien

- **Ausgabe > Bild speichern**: ein PNG-Bild des ganzen Designs, der
  aktuellen Ansicht oder eines Bereichs, den Sie auf der Arbeitsfläche
  aufziehen.
- **Ausgabe > SVG exportieren**: das Designbild als SVG, die Stiche als
  Linien in den Garnfarben, in echter Größe.
- **Ausgabe > Umrisse exportieren**: die Formen als SVG, PDF, EPS,
  DXF oder EMF.
- **Digitalisieren > Schneideplotter-Datei**: die Schnittlinien der
  Applikationsteile (SVG, DXF): die Schnittlinie mit ihrem Abstand, oder der
  Umriss.
- **Digitalisieren > Schnittbogen**: die Applikationsteile in Originalgröße
  auf Papier, mit Nummern (PDF).
- **Spezial > Vorlage**: die Strassvorlage (SVG, DXF, PDF).
- **Spezial > Zählmuster**: das Kreuzstich-Zählmuster (PDF).
- **Rahmen > Rahmenschablone**: das Rahmenfeld in voller Größe (PDF).

## Bilder im Dateimanager

Nach der Installation zeigt der Dateimanager (Explorer, Finder, der
Dateimanager von Linux) das Bild jeder Designdatei als ihr Symbol:
Projekte und Maschinendateien.

## Tipps

- Prüfen Sie das Format Ihrer Maschine (die Liste Maschine im Tab
  **Rahmen**). Die meisten Heimmaschinen lesen nur ihr eigenes Format.
- Prüfen Sie den Ordner auf dem USB-Stick. Auf USB senden benutzt den
  Ordner Ihrer Maschine.
- Siehe [Fragen und Probleme](troubleshooting), wenn die Maschine die
  Datei nicht liest.
