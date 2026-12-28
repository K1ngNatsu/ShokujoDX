---
id: objects-and-stitches
title: Objekte und Stiche
group: design
keywords: objekt, stich, steppstich, satin, füllung, tatami, applikation, schrift, vektor, stichobjekt, dichte, abstand, unterlage, leicht, stark, doppelt, zugausgleich, stichlänge, teilen, kurze stiche, flüssig, letzten stich weglassen, effekte, akkordeon, handstich, kordel, ecken, gehrung, automatischer sprung, automatischer abstand, gezackter rand, trapunto, eigenschaften, position, größe
---
# Objekte und Stiche

Ein Design ist eine Liste von Objekten. Das Programm erstellt die Stiche
jedes Objekts aus seiner Form und seinen Einstellungen. Wenn Sie die Form
oder eine Einstellung ändern, ändern sich die Stiche sofort.

## Arten von Objekten

- **Linien**: Steppstiche entlang einer Linie (einfach, dreifach oder eine
  Säule einer Stichart entlang der Linie).
- **Säulen**: Satinstiche quer über eine Säule von einer Seite zur
  anderen. Gut für Ränder und Buchstaben bis etwa 10 mm Breite.
- **Füllungen**: Stichreihen, die eine Fläche bedecken (Tatami und andere
  Füllarten).
- **Applikation**: eine Platzierungslinie, ein Stopp, ein Heftstich, ein
  Stopp und ein Abdecksatin. Ein Applikationsobjekt mit mehreren Teilen
  kann bis zu vier Stofflagen haben (Objekteigenschaften > Lagen): Jede
  Lage wird der Reihe nach gestickt, und die Abdeckungen kommen zuletzt.
  Siehe [Anleitung: eine Applikation](tutorial-applique).
- **Schrift**: Text in einer Schrift. Jeder Buchstabe hat Satin- und
  Füllteile. Siehe [Schrift und Monogramme](lettering).
- **Vektoren**: Grafik ohne Stiche. **Umwandeln** macht daraus Stickerei.
  Siehe [Vektorgrafik und Formen](artwork).
- **Stichobjekte**: Stiche aus einer Maschinendatei oder einem Fotostich.
  Das Programm stickt sie, wie sie sind. Umformen verschiebt einzelne
  Einstichpunkte, fügt sie hinzu und löscht sie. **Objekte erkennen**
  (Grafik > Umwandeln) macht daraus Steppstichobjekte, Satinsäulen und
  Füllungen, die Sie skalieren und bearbeiten können; **Umrisse
  erkennen** macht daraus Füllungen.
- **Kreuzstich** und **Strasssteine**: siehe [Spezielle
  Verzierungen](specialty).

## Objekteigenschaften

Wählen Sie ein Objekt aus, um seine Einstellungen im Bereich
**Objekteigenschaften** zu sehen. Neben jeder Einstellung steht ein Wort,
das sagt, was der Wert bedeutet, zum Beispiel „dicht“ oder „lang“. Halten
Sie den Zeiger auf den Namen einer Einstellung, um zu sehen, was sie tut.

Wählen Sie mehrere Objekte aus, um alle zu ändern. **Sticheinstellungen**
zeigt die Einstellungen des ersten Objekts einer Art (Steppstiche,
Satinsäulen, Füllungen, Applikationen oder Schrift), und eine Änderung gilt für
alle ausgewählten Objekte dieser Art. Jeder Text behält seine Wörter, seine Grundlinie und seinen Platz. Jedes Objekt behält seine anderen
Einstellungen und seine Stellen (zum Beispiel die Mitte einer radialen
Füllung). Bei Objekten mehrerer Arten wählt **Einstellungen von** die
Art. **Stichart** erstellt die ausgewählten Objekte neu als Füllungen,
Satinsäulen oder Umrisse.

- **Garn**: das Garn des Objekts.
- **Sticheinstellungen** (bei Schrift: **Schrift**): die Stichart und die
  Einstellungen der Art des Objekts.
- **Maschinenfunktionen**: siehe [Objekte ändern](editing).
- **Position und Größe**: die Stelle, die Breite und die Höhe, mit
  **Proportionen beibehalten**; **Drehen**, **Spiegeln** und **Im Rahmen
  zentrieren**. Dieser Teil ist am Anfang zugeklappt: Klicken Sie auf
  seinen Titel, um ihn zu öffnen. Die Eigenschaftsleiste unter dem
  Menüband hat die Stelle und die Größe auch.

Klicken Sie auf den Titel eines Teils, um ihn zu- oder aufzuklappen. Das
Programm behält die offenen Teile für jede Art von Objekt. In einem
schmalen Bereich steht das Wort einer Einstellung im Tooltip ihres
Schiebereglers.

## Die Einstellungen der Stiche

- **Dichte** (Abstand): der Abstand zwischen Reihen oder Satinstichen.
  Kleiner ist dichter. 0,4 mm ist normal. Zu dicht macht den Stoff steif
  und kann Nadeln brechen.
- **Stichlänge**: die Länge von Füll- und Steppstichen. Kurze Stiche folgen
  Kurven besser; lange Stiche sind schneller.
- **Winkel**: die Richtung der Reihen einer Füllung. Das Werkzeug
  **Winkel** legt ihn mit zwei Klicks fest.
- **Zugausgleich**: zusätzliche Breite, weil die Stiche den Stoff
  zusammenziehen. Dehnbarer Stoff braucht mehr.
- **Stiche teilen über**: Satinstiche, die länger sind, bekommen
  zusätzliche Einstichpunkte, damit sie nicht hängen bleiben.
- **Kurze Stiche in Kurven**: kürzere Stiche an der Innenseite enger
  Kurven und an einer Seite, die die Stiche in einem kleinen Winkel
  treffen, damit das Garn dort nicht zu dicht wird.
- **Letzten Stich weglassen**: Die Säule endet einen Stich früher, auf der
  anderen Seite. Benutzen Sie es, wo eine Säule an die nächste Säule
  anschließt.
- **Flüssig**: Der Stichwinkel ändert sich gleichmäßig entlang der Säule,
  auch dort, wo die Stichwinkellinien ihn scharf drehen.
- **Puff (3D-Schaum)**: siehe [Spezielle Verzierungen](specialty).

## Unterlage

Die Unterlage sind Stiche unter den oberen Stichen, die den Stoff halten
und die oberen Stiche anheben.

| Unterlage | Verwendung |
|---|---|
| Normal | Das Programm wählt die Unterlage nach der Größe des Objekts. |
| Leicht | Weniger Unterlage, für dünnen oder empfindlichen Stoff. |
| Stark | Mehr Unterlage, für weichen, dehnbaren Stoff oder Stoff mit hohem Flor. |
| Doppelt | Zwei Lagen, die sich kreuzen: zwei Zickzacks bei Säulen, zwei Tatamilagen bei Füllungen. |
| Spitze | Für freistehende Spitze: ein Steppstich zweimal entlang der Kante, dann ein Zickzack oder Reihen quer darüber. |
| Keine | Keine Unterlage. Benutzen Sie es für kleine Schrift und feine Details. |
| Eigene Lagen | Sie wählen die Lagen, ihren Abstand, ihren Winkel und ihre Entfernung vom Rand. |

**Eigene Lagen** beginnt mit den Lagen, die das Objekt jetzt stickt; seine
Stiche bleiben gleich, bis Sie eine Lage ändern. Bei Schrift bekommen alle
Buchstaben eine Liste: die der meisten Buchstaben. Wo schmale und breite
Buchstaben verschiedene Lagen haben, ändern sich die übrigen. Die
Liste zeigt die Lagen in der Stickreihenfolge: Ändern Sie die Art einer
Lage, verschieben oder entfernen Sie sie, oder fügen Sie eine hinzu. Eine
Säule hat Mittellinien, Kantenläufe und Zickzacks; eine Füllung hat
Kantenläufe und Reihen. Ein negativer Abstand vom Rand legt die Lage über
den Rand hinaus, zum Beispiel um einen hohen Flor um das Objekt zu halten.
Machen Sie aus dem Objekt einen Stil, um seine Lagen für andere Objekte zu
benutzen.

**Unterlage für jeden Abschnitt** (Füllungen mit geraden Reihen): Jeder
Teil der Füllung stickt seine Unterlage und dann seine Reihen. Benutzen Sie
es, wenn eine große Füllung mit Löchern oder Armen den Stoff verschiebt,
bevor ihre Reihen gestickt werden.

Der Stoff des Designs (Rahmen > Stoff) ändert die Unterlage der Objekte
mit automatischer Unterlage.

## Effekte von Säulen

![Automatischer Abstand](sample:try-auto-spacing)

![Gezackter Rand](sample:try-jagged)

![Ausblenden](sample:try-fade)

Der Teil **Effekte** der Objekteigenschaften ändert, wie eine Satinsäule
gestickt wird:

- **Akkordeon-Abstand**: Der Abstand ändert sich vom Anfang zum Ende, für
  Schattierungen. **Benutzerdefiniert**: Legen Sie den Abstand an Punkten
  entlang des Objekts fest. Füllungen aus Reihen, Ringen und Motiven haben
  ihn auch.
- **Handstich**: Die Einstichpunkte verschieben sich zufällig ein wenig,
  darum sehen die Stiche wie von Hand gestickt aus. **Handstich-Look** hat
  einen Wert für jede Art der Bewegung: entlang der Stiche (lange und kurze
  Stiche), quer zu den Stichen (andere Winkel) und dickere Stiche (einige
  werden dreimal gestickt). **Variante** gibt ein anderes zufälliges
  Aussehen.
- **Kordel**: eine Linie, ein Stopp, um eine Kordel darauf zu legen, dann
  ein offener Zickzack, der die Kordel festhält. Stellen Sie die Breite, die
  Farbe und den Namen der Kordel ein: Der Zickzack passt zur Breite, die
  3D-Ansicht zeigt die Kordel, und das Arbeitsblatt zeigt ihre Länge. Eine
  Kordel ist kein Garn, darum bleiben die Farben des Designs.
- **Ecken**: **Gehrung** (die Außenkante läuft in eine Spitze aus),
  **Gerade** (die Außenkante ist gerade abgeschnitten) oder **Überlappen**
  (die Säule endet, und eine neue beginnt über der Ecke).
- **Eckendrehung** (Gehrungsecken einer geschlossenen Linie, zum Beispiel
  einer Randkontur): wo die Stiche vor einer Ecke zu drehen beginnen. Mit
  0 drehen sie an der Ecke; ein größerer Wert beginnt die Drehung früher
  und hält die Dichte gleichmäßiger. Der Standardwert ist 1,5.
- **Automatischer Sprung**: keine zusätzlichen Einstichpunkte in langen
  Stichen; Stiche, die länger sind, als die Maschine erlaubt, gehen als
  Sprünge.
- **Abstand gemessen bei**: wo quer über die Säule der Abstand in Kurven
  gemessen wird (0 an Schiene A, 0,5 in der Mitte, 1 an Schiene B).
- **Automatischer Abstand**: Schmale Teile der Säule bekommen einen
  offeneren Abstand, breite Teile einen dichteren.
- **Gezackter Rand**: Die Randstiche enden in zufälligen Abständen, für
  Fell oder Gras. **Anderer gezackter Rand für Seite B** gibt den zwei
  Seiten verschiedene Werte, zum Beispiel eine glatte Seite.
- **Zugausgleich** in Prozent und **Zug Schiene B**: mehr Zug für breitere
  Säulen und einen eigenen Zug für Seite B.
- **Trapunto**: Verbindungen gehen entlang der Kante, nicht quer durch das
  Innere, damit das Innere gepolstert werden kann.

## Ecken einer Linie mit Breite

![Ecken](sample:try-corners)

Unter **Ecken** gibt es weitere Einstellungen für die Art der Ecke:

- **Längste Spitze** (**Gehrung**): wie weit eine scharfe Spitze
  hinausgeht, in halben Breiten der Säule. Eine längere Spitze wird flach
  abgeschnitten. Mit 1 sind die Ecken flach; mit 5 behält auch eine sehr
  scharfe Ecke ihre Spitze.
- **Ecken ab** (**Gerade** und **Überlappen**): Die Linie hat eine Ecke, wo
  sie stärker als dieser Winkel abknickt. Bei einem kleineren Knick geht die
  Säule herum.
- **Überlappung** (**Überlappen**): wie weit jeder Teil über die Ecke
  hinausgeht. 50 % füllt eine rechtwinklige Ecke.

## Dichte und Wiederholungen von Säulen

Der Teil **Dichte und Wiederholungen** der Objekteigenschaften hat weitere
Einstellungen für Satinsäulen und für Linien mit einer Breite:

- **Jeden Stich wiederholen**: Jeder Deckstich wird 3- oder 5-mal auf
  denselben Einstichen gestickt, für dicke Linien (auch für den E-Stich und
  die anderen Arten). Benutzen Sie dabei einen größeren Abstand.
- **Abstand für das Garn**: der Abstand in Prozent. **Vom Garn** nimmt ihn
  von der Stärke des Garns: etwa 82 % für Garn der Stärke 60, 183 % für
  Garn der Stärke 12.
- **Eigene Tabelle für automatischen Abstand** (wenn **Automatischer
  Abstand** an ist): der Abstand für jede Breite der Säule. Die erste
  Tabelle ergibt die Stiche des automatischen Abstands ohne Tabelle.
- **Kurze Stiche unter** und **Kürzer um** (mit kurzen Stichen in Kurven):
  wie nah die Einstiche einer Seite liegen, wo die kurzen Stiche beginnen,
  und wie viel kürzer sie sind. Die normalen Werte sind 0,25 mm und 15 %.

Ein Stil behält diese Einstellungen für andere Objekte, und die aktuellen
Eigenschaften geben sie den nächsten Objekten, die Sie zeichnen.

## Die aktuellen Eigenschaften

Neue Objekte bekommen die **aktuellen Eigenschaften**: die Einstellungen
der Eigenschaftsleiste und des Bereichs Stile. **Rahmen > Aktuell machen**
übernimmt die Einstellungen der ausgewählten Objekte; **Aktuelle
anwenden** gibt den ausgewählten Objekten die aktuellen Eigenschaften.
Siehe [Stoffe, Stile und Vorlagen](fabrics-and-styles).

## Sticharten

Jede Art von Objekt hat Sticharten: Linien können Motivlinien oder Säulen
sein, Säulen können Zickzack, E-Stich und mehr sein, Füllungen können
Kontur-, Spiral-, Motivfüllungen und mehr sein. Siehe
[Sticharten](stitch-types).
