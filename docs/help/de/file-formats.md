---
id: file-formats
title: Dateiformate
group: reference
keywords: format, datei, endung, lesen, schreiben, öffnen, importieren, exportieren, dst, vp3, pes, pec, exp, jef, xxx, sew, hus, shv, tbf, tap, u01, dsb, dsz, 10o, dat, embproj, svg, pdf, ai, emf, wmf, png, jpeg, bmp, tiff, gif, gpl, csv, dxf, zip, inkstitch, ink/stitch
---
# Dateiformate

## Maschinendateien, die das Programm schreibt

| Format | Maschinen | Farben |
|---|---|---|
| DST | Tajima, die meisten Mehrnadelmaschinen | nein |
| VP3 | Husqvarna Viking, Pfaff | ja |
| PES | Brother, Babylock | ja |
| PEC | Brother (der Maschinenteil von PES) | ja |
| EXP | Melco, Bernina | nein |
| JEF | Janome | ja |
| XXX | Singer | ja |
| TBF | Tajima, mit Nadeln und Farben | ja |
| TAP | Happy | nein |
| U01 | Barudan, mit der Langsam-Funktion | nein |
| HUS | Husqvarna Viking (ein Test) | ja |
| SEW | Janome (ein Test) | ja |

Für ein Format ohne Farben kann **Design ausgeben** Garnfarbdateien (INF,
EDR, COL) neben die Maschinendatei schreiben. TBF- und U01-Dateien haben
die Nadel jeder Farbe (siehe **Rahmen > Nadeln**); für DST, TAP und EXP
gibt das Arbeitsblatt die Nadelfolge an, die Sie an der Maschine
eintippen. DST und TAP haben keinen Code für den Fadenschnitt: siehe
**Rahmen > Maschineneinstellungen**.

**HUS** und **SEW** sind ein Test: Das Programm und ein anderes
Leseprogramm lesen diese Dateien richtig, aber noch keine Maschine hat eine
gestickt. Nehmen Sie VP3 für eine Husqvarna Viking und JEF für eine Janome,
wenn die Maschine sie liest, und testen Sie eine HUS- oder SEW-Datei zuerst
auf Reststoff. Ein Stopp ist in beiden ein Farbwechsel zur selben Farbe.
Eine SEW-Datei hat höchstens 12 Farben, und ein Stopp zählt als eine: Das
Programm sagt es und schreibt kein Design mit mehr. Eine SEW-Datei hat
keinen Code für den Fadenschnitt: Die Maschine schneidet den Faden an einem
langen Sprung.

## Maschinendateien, die das Programm liest

**Datei > Öffnen** und **Grafik > Importieren** lesen diese Formate, als
Stichobjekte:

DST, VP3, PES, PEC, EXP, JEF, XXX, SEW, HUS, SHV, TBF, TAP, DSB, DSZ,
10O, 100, U01, DAT, EXY, FXY, GT, STX, PHB, PHC, BRO, EMD, INB, JPX, KSM,
MAX, MIT, NEW, PCD, PCQ, PCS, PCM, SPX, STC, ZHS und ZXY.

Eine Maschinendatei hat Einstichpunkte, keine Formen. Um sie zu skalieren
und die Dichte zu behalten, benutzen Sie **Grafik > Umwandeln > Objekte
erkennen** (Steppstichobjekte, Satinsäulen und Füllungen mit ihren
Einstellungen) oder **Umrisse erkennen** (Füllungen der Fläche).

## Ink/Stitch-Dateien

Ink/Stitch speichert seine Einstellungen in SVG-Dateien. **Datei >
Öffnen** öffnet eine SVG-Datei von Ink/Stitch als neues Design, und
**Grafik > Importieren** fügt ihre Objekte zum offenen Design hinzu. Die
Formen werden Objekte mit ihren Stichtypen und Einstellungen:

- Füllungen: Tatami, Kontur, geführt, kreisförmig, Mäander, Kreuzstich und
  linearer Verlauf, mit dem Winkel, dem Reihenabstand, der Stichlänge und
  der Unterlage.
- Satinsäulen: die Schienen und die Sprossen, der Abstand, die
  Zugkompensation und die Unterlage.
- Linien: Steppstich, Bohnenstich, Zickzack, Welle und manuelle Stiche.
- Befehle: Schneiden, Stopp, Start- und Endpunkt und der Zielpunkt. Eine
  Form oder eine Ebene, die Ink/Stitch nicht näht, wird ein Vektorobjekt.

Die Garnfarben sind die Farben der Formen. Nennt die Datei eine
Garnpalette, die eine Garnkarte des Programms ist, bekommen die Garne ihre
Namen und Nummern. Eine Einstellung, die das Programm nicht liest, steht
in den Notizen, die nach dem Öffnen erscheinen.

**Ausgabe > Für Ink/Stitch exportieren** (auch im Menü Datei) schreibt das
Design als SVG-Datei von Ink/Stitch: Füllungen, Satinsäulen, Linien,
Schrift (die Teile ihrer Buchstaben) und Applikationen (die
Platzierungslinien, die Heftlinien und die Abdecksäulen, mit einem Stopp
nach jedem Schritt), mit ihren Einstellungen und Befehlen. Die Notizen
nennen die Objekte und Einstellungen, die Ink/Stitch nicht hat. **Schrift
> Schriften > Ink/Stitch-Schrift…** wandelt eine Schrift von Ink/Stitch
um: siehe [Schrift](lettering).

## Andere Dateien

| Datei | Lesen | Schreiben | Verwendung |
|---|---|---|---|
| EMBPROJ | ja | ja | Das Projekt dieses Programms: alle Objekte und Einstellungen. |
| SVG | ja | ja | Vektorgrafik und Ink/Stitch-Designs hinein; Umrisse, das Designbild und Schneideplotter-Dateien hinaus. |
| PDF | ja | ja | Vektorgrafik hinein; Umrisse, Arbeitsblätter, Zählmuster und Vorlagen hinaus. |
| AI, EPS, PS, EMF, WMF | ja | EPS, EMF | Vektorgrafik. |
| SVGZ, PLT (HPGL), CGM | ja | nein | Vektorgrafik: eine gepackte SVG-Datei, eine Plotterdatei, ein binäres CGM-Bild. |
| CDR | nein | nein | Keine öffentliche Beschreibung: Speichern Sie die Datei als SVG, PDF oder EPS. |
| PNG, JPEG, BMP, TIFF, GIF | ja | PNG, GIF | Hintergrundbilder hinein; Designbilder und animierte GIF-Bilder hinaus. |
| DXF | ja | ja | Zeichnungen hinein, als Grafik oder als Skizze; Umrisse, Schneideplotter-Dateien für Applikationen und Strassvorlagen hinaus. |
| CSV | ja | ja | Garnkarten, Teamnamen und das Fadenlager hinein; Designeigenschaften, die Designliste, das Fadenlager und die Fäden zum Kaufen hinaus. |
| GPL | ja | nein | Garnkarten (GIMP-Paletten). |
| EMBFONT, BDF, FON | ja | EMBFONT | Stickschriften und Alphabete; Bitmap-Schriften. |
| TTF, OTF | ja | nein | TrueType- und OpenType-Schriften des Computers. |
| ZIP | ja | ja | Ressourcenpakete; die Dateien von Per E-Mail senden. |

## Projekte und ältere Versionen des Programms

Ein Projekt (EMBPROJ) öffnet sich in einer älteren Version des Programms, wenn
diese es gleich sticken kann. Hat das Design eine Einstellung, die Version
0.9.0 nicht kennt, zum Beispiel wiederholte Satinstiche, eigene Vernähstiche
oder Buchstaben mit eigenem Garn, dann meldet diese Version, dass die Datei
neuer ist, und öffnet sie nicht. Ein zweites Hintergrundbild und Stoffbilder
kennt sie nicht: Sie öffnet das Design ohne sie, und wenn sie es speichert,
sind sie weg.

## Namen von Maschinen und Formaten

Die Namen von Maschinen, Dateiformaten und Garnmarken in diesem Programm
sind Marken ihrer Inhaber. Sie sagen nur, welche Dateien das Programm
liest und schreibt. Die Hersteller haben das Programm nicht getestet oder
freigegeben. Testen Sie jedes neue Design zuerst auf Reststoff.
