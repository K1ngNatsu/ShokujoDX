---
id: lettering-from-shapes
title: Schrift aus Formen
group: design
keywords: logo, logotext, textumrisse, umrisse, formen, vektortext, buchstaben, keine schriftart, text umwandeln, satinbuchstaben, schrift aus formen
---
# Schrift aus Formen

Der Text eines Logos besteht oft aus Formen ohne Schriftart: Umrisse in
einer SVG-, PDF- oder EPS-Datei. **Schrift > Schrift aus Formen** macht
aus diesen Formen eine Schrift. Die Schrift-Engine stickt jede Form so,
wie sie einen Buchstaben einer Schriftart stickt: Sie teilt den Buchstaben
in Striche, legt Satinsäulen entlang der Striche und findet eine
Stickreihenfolge mit wenigen Fadenschnitten.

## Schrift aus Formen machen

1. Importieren Sie das Logo (**Datei > Grafik importieren**) oder zeichnen
   Sie die Buchstaben als Füllungen.
2. Wählen Sie die Füllungen, Satinsäulen oder Vektorformen des Textes
   aus. Wählen Sie die anderen Teile des Logos nicht aus.
3. Klicken Sie auf **Schrift > Schrift aus Formen** (auch in **Grafik >
   Umwandeln**). Ein kleines Fenster zeigt den Fortschritt. Klicken Sie auf **Stopp**, um die Formen so zu
   lassen, wie sie sind.
4. Die Formen werden zu Schriftobjekten. Jedes Schriftobjekt stickt an der
   Stelle der ersten seiner Formen, mit dem Faden der Formen.

**Rückgängig** bringt die Formen zurück.

## Wie das Programm die Buchstaben findet

- Jede einzelne Form ist ein Buchstabe. Eine kleine Form über oder unter
  einem Buchstaben (der Punkt eines „i“, ein Akzent) ist ein Teil dieses
  Buchstabens. Eine Form in einem Loch eines Buchstabens (der Punkt in
  einer Null) ist auch ein Teil dieses Buchstabens.
- Buchstaben mit Strichen von etwa gleicher Breite sind ein Schriftobjekt.
  Text einer anderen Größe (eine Zeile kleiner Text unter einem großen
  Namen) wird ein zweites Schriftobjekt.
- Formen mit verschiedenen Fäden oder Farben werden verschiedene
  Schriftobjekte.
- Die Satinsäulen eines Fadens sind zusammen eine Fläche, so sind die
  Säulen, die **Zu Satin** oder **Bild zu Design** aus einem Buchstaben
  gemacht hat, ein Buchstabe. Die ausgewählten Steppstiche in dieser
  Fläche (die Verbindungen zwischen den Säulen) gehen mit ihnen.
- Eine Form ohne Fläche (eine Linie) ist kein Buchstabe. Sie bleibt, wie
  sie ist.
- Die Höhe der Schrift ist die Höhe ihrer Großbuchstaben (oder ihrer
  hohen Buchstaben) über der Grundlinie. Die Grundlinie ist die Linie, auf
  der die Buchstaben stehen: Die Unterlängen von g, p und y gehen unter
  sie, auch in einem Wort, in dem die meisten Buchstaben Unterlängen
  haben. Ein Komma unter der Zeile ist ein Buchstabe der Zeile.
- Die Zeilen werden nacheinander genäht, von oben. Jede Zeile nach der
  ersten wird von ihrem Ende genäht, das dem Ende der Zeile davor näher
  ist. So wird eine Zeile unter einer Zeile, die rechts endet, von rechts
  nach links genäht, und die Nadel geht nicht über das Logo zurück.

## Die Schrift ändern

Schrift aus Formen hat die Einstellungen jeder Schrift: die Höhe, die
Stichart (**Automatisch**, **Satin** oder **Füllung**), die Unterlage, den
Zugausgleich, **Fett** und **Kursiv**, die Hülle, Gehrungsecken und die
Aussparung. Sie können einzelne Buchstaben verschieben, drehen und
skalieren. Die Buchstaben bleiben an ihrer Stelle im Logo.

Sie hat keinen Text und keine Schriftart. Sie können also nicht darin
tippen und ihre Schriftart nicht ändern. Die Objektliste zeigt „Schrift
aus Formen“.

## Die Buchstaben neu machen

Ein Design behält die Buchstaben der Programmversion, die sie gemacht hat.
So stickt es nach einem Update gleich. Eine neuere Version kann bessere
Buchstaben machen (zum Beispiel weniger Fadenschnitte zwischen den
Buchstaben). Um sie zu bekommen, wählen Sie die Schrift aus und klicken
Sie auf **Schrift > Buchstaben neu machen** (auch im Objektmenü).

- Die Buchstaben bleiben an ihrer Stelle, mit ihren Einstellungen und den
  Änderungen einzelner Buchstaben.
- Ein kleines Fenster zeigt den Fortschritt. Klicken Sie auf **Stopp**, um
  die Buchstaben so zu lassen, wie sie sind.
- Wenn sich kein Buchstabe ändert und die Zeilen in derselben
  Reihenfolge genäht werden, ändert sich das Design nicht.

**Rückgängig** bringt die Buchstaben von vorher zurück.

## Japanischer Text

Das Programm weiß nicht, welche Zeichen die Formen sind. Wenn der Text
Japanisch ist (Kana und Kanji), wählen Sie die Schrift aus und aktivieren
Sie **Japanischer Text** in den Objekteigenschaften. Das Programm macht
die Buchstaben mit den Schritten japanischer Buchstaben neu: Die Enden
der Striche bleiben in den Formen. Deaktivieren Sie es, um zu den
Schritten lateinischer Buchstaben zurückzukehren. **Buchstaben neu
machen** behält die Wahl.

## Tipps

- Mit **Automatisch** sticken sehr schmale Striche als Laufstiche und sehr
  breite Striche als Tatami, wie bei Schrift in einer Schriftart. Ein
  Buchstabe, den die Säulen nicht gut bedecken, stickt als Füllung. Mit
  **Satin** sticken alle Buchstaben als Satinsäulen.
- Wenn ein Buchstabe nicht richtig aussieht, geben Sie ihm eine eigene
  Stichart: Wählen Sie die Schrift aus, nehmen Sie das Werkzeug
  **Umformen**, klicken Sie auf die Raute des Buchstabens und stellen Sie
  **Stichart** in den Objekteigenschaften ein.
- Text, der in der Datei noch Text ist (keine Umrisse), wird nicht
  importiert. Wandeln Sie den Text zuerst in Ihrem Zeichenprogramm in
  Umrisse (Pfade) um.
