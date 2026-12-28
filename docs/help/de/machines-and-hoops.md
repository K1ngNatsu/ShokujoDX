---
id: machines-and-hoops
title: Maschinen und Rahmen
group: production
keywords: maschine, topaz, husqvarna, brother, tajima, mehrnadel, nadeln, nadel, nadelfolge, garnwechsel, nadelplan, format, tempo, stickzeit, zeit für farbwechsel, zeit für fadenschnitt, dst fadenschnitte, sprünge für einen fadenschnitt, rahmen, feld, rand, meine rahmen, eigener rahmen, automatischer rahmen, rahmen drehen, design drehen, rahmenwinkel, rahmenoptionen, platzierung, automatisch zentrieren, anfangspunkt, endpunkt, rahmenschablone, drucken, mehrposition, maschinenbibliothek, brother, baby lock, janome, elna, pfaff, singer, bernina, allgemein, meine maschinen, maschine hinzufügen, maschine exportieren, maschine importieren
---
# Maschinen und Rahmen

## Die Maschine

Die Liste **Maschine** (Rahmen > Maschine und Rahmen) legt die Maschine
des Designs fest. Die Maschine legt fest:

- das Dateiformat von Exportieren und Auf USB senden (zum Beispiel VP3 für
  die Husqvarna Viking Designer Topaz 20, PES für Brother, DST für die
  meisten Mehrnadelmaschinen);
- den längsten Stich und die Rahmen der Maschine;
- das Tempo und die Zeiten für die Stickzeit.

Beim ersten Start fragt das Programm nach Ihrer Maschine und Ihrem Rahmen.
Neue Designs beim Start benutzen sie; bis Sie eine wählen, benutzen sie
die allgemeine Maschine mit einem Rahmen von 130 × 180 mm. Eine Maschine
oder einen Rahmen, die Sie in diesem Bereich wählen, behält das Programm
auch für den nächsten Start. Wenn Sie eine Maschine wählen und der Rahmen
des Designs nicht auf sie passt, wechselt der Rahmen zum kleinsten Rahmen
der Maschine, in den das Design passt (ein Kappenrahmen zu einem
Kappenrahmen); eine Meldung an der Arbeitsfläche sagt, welchen.

Um eine Maschine zu finden, geben Sie einen Teil ihrer Marke oder ihres
Namens in das Feld **Suchen** oben in der Liste ein, zum Beispiel PE800
oder Tajima. Ohne Suchtext zeigt die Liste zuerst **Ihre Maschinen**:
die allgemeine Maschine, die Maschine des ersten Starts, die zuletzt
gewählten Maschinen und Ihre eigenen Maschinen. Unter **Alle Maschinen**
hat jede Marke einen Abschnitt mit ihren Modellen. Der Tooltip einer
Maschine zeigt ihre Dateiformate, ihren größten Rahmen und ihre Nadeln:
Vergleichen Sie sie mit dem Handbuch Ihrer Maschine. Beim ersten Start
wählen Sie zuerst die Marke, dann das Modell.

**Maschineneinstellungen** (Rahmen > Maschine und Rahmen) hat:

- **Tempo** (Stiche pro Minute) und die Zeit eines **Farbwechsels**, eines
  **Fadenschnitts** und eines **Stopps**. Die Designinfo und das
  Arbeitsblatt benutzen sie für die Stickzeit.
- **Fadenschnitte in DST- und TAP-Dateien**: Diese Formate haben keinen
  Code für den Fadenschnitt, darum sagen einige kurze Sprünge der Maschine,
  dass sie den Faden schneiden soll. Ändern Sie **Sprünge für einen
  Fadenschnitt** und **Länge jedes Sprungs** nur, wenn Ihre Maschine nicht
  schneidet oder zu oft schneidet.
- **Maschinendateien** (zuerst geschlossen): was die Dateien dieser Maschine
  haben. Ändern Sie es nur, wenn Ihre Maschine es braucht:
  - **Am Anfang**: ein Stopp vor dem ersten Stich, **Leere Sprünge** (manche
    Maschinen benutzen sie als Befehl) und **Leere Stiche** (weitere Einstiche
    im ersten Loch).
  - **Am Ende**: **Leere Sprünge**, ein Stopp vor dem Endcode und für DST das
    Byte 1A nach dem Endcode.
  - **Keine Fadenschnitte**: für eine Maschine ohne Fadenschneider. Sie
    schneiden die Fäden von Hand. **Aber ein Fadenschnitt am Ende** behält den
    letzten.
  - **Stopp beim Farbwechsel** (TBF und U01): ein Stopp anstelle des Codes, der
    die Nadel wechselt.
  - **Keine Codes für langsam und schnell** (U01).
  - **Kürzester Stich**: Das Programm lässt kürzere auf einer Linie weg. Die
    Vernähstiche bekommen diese Länge. Schmaler Satin und Schnittlinien
    behalten ihre Stiche; die Designinfo sagt Ihnen, wie viele kürzer sind.

  Die Stiche auf der Arbeitsfläche, die Zeit, die Blätter und alle Dateien
  folgen. Das Fenster zeigt nicht, was das Format der Maschine nicht enthalten
  kann, und sagt es in seiner letzten Zeile: Zum Beispiel schneidet die
  Maschine einer PES-Datei an jedem Sprung.
- **Köpfe**, **Ein Stück einspannen**, **Rahmenwechsel** und **Die nächsten
  Stücke einspannen, während die Maschine stickt**: für die Laufzeit eines
  Auftrags. Siehe [Aufträge, Angebote und Laufzeiten](quotes).

![Die Gruppe Maschine und Rahmen](to-machine-machine-hoop)

## Die Maschinenbibliothek und Ihre eigenen Maschinen

Die Liste **Maschine** hat Maschinen von Brother, Baby Lock, Janome, Elna,
Husqvarna Viking, Pfaff, Singer, Bernina und bernette sowie
Mehrnadelmaschinen. Jede hat ihr Dateiformat, ihr größtes Stickfeld und
die Standardrahmengrößen, die hineinpassen, aus den öffentlichen Daten
des Herstellers. Einige Werte sind nicht bestätigt (zum Beispiel das
Tempo oder die Lage eines Rahmens an der Maschine): Lesen Sie das Handbuch
Ihrer Maschine, und benutzen Sie **Design drehen**, wenn Ihre Maschine
den Rahmen anders hält.

Wenn Ihre Maschine nicht in der Liste ist, benutzen Sie eine
**allgemeine** Maschine für ihr Dateiformat (PES, JEF, VP3, EXP oder DST),
oder fügen Sie Ihre eigene Maschine hinzu:

1. Klicken Sie auf **Rahmen > Meine Maschinen** und dann auf **Meine
   Maschine hinzufügen…** (der erste Start hat diese Schaltfläche auch).
2. Geben Sie den Namen und die Marke ein. Wählen Sie die
   **Dateiformate**, die die Maschine liest, und das **Format für neue
   Dateien**.
3. Stellen Sie die **Nadeln**, das **Tempo** und den **längsten Stich**
   ein, und wählen Sie die Rahmen. Ein Rahmen, der nicht in der Liste ist:
   Fügen Sie ihn zuerst unter **Rahmen > Meine Rahmen** hinzu.
4. Klicken Sie auf **Speichern**. Die Maschine ist jetzt in der Liste
   **Maschine**.

**Exportieren…** schreibt die Maschine (mit Ihren eigenen Rahmen, die sie
benutzt) in eine Datei. **Importieren…** fügt die Maschinen einer solchen
Datei hinzu, zum Beispiel von einer Freundin mit derselben Maschine.

**Maschine aus der Bibliothek kopieren…** (Rahmen > Meine Maschinen)
beginnt Ihre eigene Maschine mit einer Maschine der Bibliothek: ihre
Formate, Rahmen, Nadeln und ihr Tempo. Ändern Sie, was an Ihrer Maschine
anders ist, und klicken Sie dann auf **Speichern**.

## Nadeln einer Mehrnadelmaschine

Eine Mehrnadelmaschine hat auf jeder Nadel ein Garn und geht von selbst zur
Nadel der nächsten Farbe. **Nadeln** (Rahmen > Maschine und Rahmen) zeigt:

- **Nadeln der Maschine**: die Zahl der Nadeln. Das Profil der
  Maschine legt sie fest; ändern Sie sie, wenn Ihre Maschine eine andere
  Zahl hat. **Zurücksetzen** benutzt wieder die Zahl des Profils. Eine Maschine mit einer Nadel hat
  keinen Nadelplan.
- **Farben in Stickreihenfolge**: die Nadel jeder Farbe. **Auto** lässt ein
  Garn auf der Nadel, die es hat (eine Farbe, die zweimal gestickt wird,
  benutzt eine Nadel), und setzt ein neues Garn auf eine freie Nadel.
  Wählen Sie eine Nadelnummer, um dem Garn eine eigene Nadel zu geben;
  Rückgängig nimmt es zurück.
- **Nadeln am Anfang**: das Garn, das jede Nadel vor dem Start haben muss,
  und das Garn, das jetzt auf der Maschine ist. **einfädeln** zeigt die
  Garne, die zu wechseln sind.
- **Nadelfolge**: die Nadel jeder Farbe in Stickreihenfolge. Tippen Sie sie
  für DST-, TAP- und EXP-Dateien an der Maschine ein; TBF- und U01-Dateien
  haben die Nadeln. In DST-, TAP- und EXP-Dateien hat ein Stopp den Code eines
  Farbwechsels, darum hat er auch einen Eintrag: Tippen Sie seine Nadel noch
  einmal ein.
- **Diese Fäden auf der Maschine lassen**: Nachdem Sie das Design gestickt
  haben, sind seine Garne auf den Nadeln. Das nächste Design benutzt sie,
  wo es kann, damit Sie weniger Garne wechseln. **Maschinenfäden löschen**
  vergisst sie.

Wenn das Design mehr Garne hat, als die Maschine Nadeln hat, bekommt eine
Nadel während des Designs ein neues Garn: ein **Garnwechsel** (*). TBF-
und U01-Dateien halten die Maschine dort an, das Arbeitsblatt sagt, welches
Garn auf welche Nadel kommt, und die Stickzeit zählt einen Stopp. Die
Designinfo zeigt eine Warnung.

Das Produktions-Arbeitsblatt hat eine Spalte **Nadel**, die **Nadeln am
Anfang**, die Nadelfolge und die Garnwechsel. Eine geöffnete TBF- oder
U01-Datei behält ihre Nadeln.

![Das Fenster Nadeln](multi-needle-needles)

## Der Rahmen

Die Liste **Rahmen** legt den Rahmen fest. Die Arbeitsfläche zeigt das
Rahmenfeld (wohin die Nadel gehen kann) und den Sicherheitsrand.

- **Meine Rahmen** kommt zuerst in der Liste, dann die Rahmen der
  Maschine, dann die anderen Rahmen. Ein Rahmen, den die Maschine nicht
  benutzen kann, zeigt eine Warnung.
- **Freies Feld** hat keinen Rahmen.
- **Automatischer Rahmen** wählt den kleinsten Rahmen, in den das Design
  passt, aus Meine Rahmen (sonst aus den Rahmen der Maschine). Das Design
  dreht sich um 90°, wenn es so in einen kleineren Rahmen passt.
- **Rahmen zeigen** zeigt oder verbirgt den Rahmen auf der Arbeitsfläche.
- Der **Sicherheitsabstand im Rahmen** (Optionen) ist ein Abstand innerhalb
  des Felds. Stiche außerhalb des Rands bekommen eine Warnung in der
  Designinfo; Stiche außerhalb des Felds sind ein Fehler.

Oben auf der Arbeitsfläche ist die Rückseite der Maschine, und die
Rahmenbreite geht an der Maschine von links nach rechts.

## Das Design oder den Rahmen drehen

- **Design drehen** dreht das ganze Design im Rahmen um 90° im
  Uhrzeigersinn.
- **Rahmen nach links drehen** und **Rahmen nach rechts drehen** drehen den
  Rahmen um 15°. Das Design dreht sich mit dem Rahmen und behält seine
  Stelle darin, die Maschinendatei ändert sich also nicht. Das Bild hinter
  dem Design dreht sich nicht.
- **Rahmenoptionen > Rahmenwinkel** legt den Winkel als Zahl fest.
  Schalten Sie **Design mit dem Rahmen drehen** aus, um nur den Rahmen zu
  drehen, damit ein Design schräg hineinpasst: Dann dreht die
  Maschinendatei die Stiche zurück, damit das Design so gestickt wird,
  wie Sie es sehen.

## Meine Rahmen

**Rahmen > Meine Rahmen** listet die Rahmen auf. Markieren Sie **Habe ich**
für die Rahmen, die Sie haben: Automatischer Rahmen und die Rahmenliste
benutzen sie zuerst.

**Neuer Rahmen…** fügt einen eigenen Rahmen hinzu: den **Namen**, die
**Form** (Rechteck, abgerundetes Rechteck, Oval oder Kreis), die **Breite**
und **Höhe** des Felds und den **Eckenradius**. Die Größe ist das
stickbare Feld, nicht der Rahmen selbst. Ein Mehrpositionsrahmen hat
**Positionen**: die Mitte jeder Position von der Rahmenmitte aus.
**Halbe Drehung** ist für einen Rahmen, der in dieser Position um eine
halbe Drehung gedreht an die Maschine kommt. **Gedrehte Position
hinzufügen** macht aus der ersten Seite eines solchen Rahmens die zweite.
**Bearbeiten** und **Löschen** ändern Ihre Rahmen.

## Rahmenoptionen

**Rahmen > Rahmenoptionen** hat:

- **Platzierung**: **Manuell** (der Rahmen bleibt, wo Sie ihn hinsetzen)
  oder **Automatisch zentrieren** (die Rahmenmitte folgt der Mitte des
  Designs).
- **Den Rahmen zeigen** und den **Rahmenwinkel**.
- **Automatischer Anfang und Ende**: Die Nadel geht vor dem ersten Stich
  zum Anfangspunkt und nach dem letzten Fadenschnitt zum Endpunkt. Wählen
  Sie die Rahmenmitte, eine Stelle am Rahmen des Designs (zum Beispiel
  **Oben links**) oder **Aus**. Dort wird kein Stich gestickt. VP3-Dateien
  haben keine Sprünge, darum legt der Anfangspunkt dort nur fest, wo das
  erste Objekt beginnt.

## Die Rahmenschablone

**Rahmen > Rahmenschablone** speichert das Rahmenfeld in voller Größe als
PDF, mit den Mittellinien und dem Design. Drucken Sie es mit 100 % und
legen Sie es auf den Stoff, um das Design an die richtige Stelle zu
setzen. Ein großer Rahmen wird auf mehr Blätter gedruckt.

## Designs, die größer als der Rahmen sind

Siehe [Designs, die größer als der Rahmen sind](hooping).
