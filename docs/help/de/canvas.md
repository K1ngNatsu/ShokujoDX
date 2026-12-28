---
id: canvas
title: Die Arbeitsfläche und die Auswahl
group: design
keywords: andocken, angedockt, befehlsfenster, ecke, arbeitsfläche, zoom, verschieben, bewegen, ansicht, auswählen, auswahl, kreuzend, rahmen, lasso, schubsen, pfeil, griffe, skalieren, ausblenden, raster, hilfslinien, lineale, linealmarke, konstruktionslinie, konstruktionspunkt, gestrichelt, hilfslinie sperren, hilfslinienfarbe, schnittpunkt, einrasten, messen, ansichten, geteilte ansicht, übersicht, anderes design, vergleichen, nebeneinander, bereiche, dunkler modus, zwei Designs, beide Designs, in ein anderes Design kopieren, in ein anderes Design verschieben, auf einen Tab ziehen
---
# Die Arbeitsfläche und die Auswahl

Die Arbeitsfläche zeigt den Rahmen und das Design. Oben auf der
Arbeitsfläche ist die Rückseite der Maschine.

## Zoomen und verschieben

- Drehen Sie das Mausrad, um am Zeiger zu zoomen.
- Ziehen Sie mit der mittleren oder der rechten Maustaste, um die Ansicht
  zu verschieben. Am Rand der Arbeitsfläche springt der Zeiger auf die
  andere Seite, und die Ansicht bewegt sich weiter (**Endloses
  Verschieben** in den Optionen). Unter Linux mit Wayland bleibt der
  Zeiger am Rand stehen, und die Ansicht bewegt sich mit der Maus weiter.
- Doppelklicken Sie mit dem Mausrad, um das ganze Design so groß wie
  möglich zu sehen (**Ansicht > Auf Design zoomen**).
- Drücken Sie [Pos1](key:ZoomExtents), um den Rahmen und das ganze Design zu sehen
  (**Ansicht > Alles zeigen**).
- **+** und **-** zoomen hinein und heraus (**Ansicht > Vergrößern**,
  **Verkleinern**). Die Optionen legen den Zoomschritt fest.
- **Ansicht > Zoom** hat auch **Zoom 100 %** (die echte Größe; kalibrieren
  Sie den Bildschirm in den Optionen), **Auf Rahmen zoomen**, **Auf Auswahl
  zoomen**, das Werkzeug **Zoom** (einen Rahmen ziehen), eine Liste von
  Zoomfaktoren sowie ½× und 2×.
- **Vorherige Ansicht** geht zur Ansicht vor dem letzten Zoom zurück.

## Weitere Ansichten

- **Ansicht > Übersicht** zeigt ein kleines Fenster mit dem ganzen Design.
  Ziehen Sie darin, um die Ansicht zu verschieben.
- **Ansicht > Zoom > Ansichten** hat:
  - **Geteilte Ansicht**: eine zweite Ansicht neben der ersten, mit eigenem
    Zoom und eigener Garnansicht. Benutzen Sie sie, um die echte Größe und
    ein Detail gleichzeitig zu sehen.
  - **Neue Ansicht**: bis zu drei weitere Ansichten des Designs.
  - **Anderes Design**: ein anderes offenes Design neben diesem (siehe
    unten).

## Zwei Designs nebeneinander

**Ansicht > Zoom > Ansichten > Anderes Design** zeigt ein zweites offenes Design, und
Sie können an beiden arbeiten. Derselbe Befehl oder das × über einer Ansicht
führt zurück zu einer Ansicht.

- Das aktive Design hat einen farbigen Rahmen, einen Stift und seinen Namen in
  Fettschrift. Die Bereiche, die Fenster, die Tasten und Rückgängig wirken
  nur auf dieses Design.
- Klicken Sie in die andere Ansicht, um ihr Design zum aktiven zu machen.
  Dieser erste Klick tut sonst nichts, aber das Ziehen eines Objekts geht
  sofort. Das Mausrad zoomt die Ansicht unter dem Zeiger.
- Jede Ansicht hat ihren eigenen Zoom, ihre Ansichtsoptionen und ihren
  Stich-Player, und jedes Design seinen eigenen Rahmen und seine Maschine. Die
  Liste über einer Ansicht zeigt dort ein anderes offenes Design. Für zwei
  Ansichten eines Designs benutzen Sie **Neue Ansicht**.
- Ziehen Sie Objekte in die andere Ansicht: Sie werden dorthin **kopiert**.
  Halten Sie **Umschalt**, um sie zu **verschieben**. Ein Zeichen am Zeiger
  sagt, was geschieht. Auf einem Touchscreen fragen Schaltflächen nach dem
  Loslassen. **Esc** beendet das Ziehen. Loslassen neben den Ansichten nimmt
  das Verschieben zurück.
- Ziehen Sie Objekte auf den Tab eines Designs: Sie kommen dort an dieselbe
  Stelle, auch wenn nur ein Design zu sehen ist.
- Die Kopien behalten ihre Größe, und ihre Garnfarben kommen mit. Wie
  beim Einfügen kommen die Verknüpfung mit einer Skizze und die ursprünglichen
  Formen einer Applikation nicht mit. Das Ziehen
  ist ein Rückgängig-Schritt in jedem Design, das sich ändert. Um ein
  Verschieben zurückzunehmen, benutzen Sie Rückgängig in beiden Designs.
- Auf einem hohen Bildschirm liegt eine Ansicht über der anderen. Auf einem
  kleinen Bildschirm ist jede Ansicht ein Tab. Ziehen Sie die Linie zwischen
  den Ansichten, um ihre Größe zu ändern.

## Objekte auswählen

- Klicken Sie auf ein Objekt, um es auszuwählen. **Strg+Klick** fügt ein
  Objekt hinzu oder entfernt es. **Umschalt+Klick** wählt alle Objekte
  zwischen zwei Objekten der Stickreihenfolge aus.
- Ziehen Sie einen Rahmen nach **rechts**: Er wählt die Objekte aus, die
  ganz im Rahmen sind. Ziehen Sie einen Rahmen nach **links**: Er wählt
  die Objekte aus, die er berührt.
- [Tab](key:SelectNext) und [Umschalt+Tab](key:SelectPrev) wählen das nächste und das vorherige Objekt
  der Stickreihenfolge aus.
- [Strg+A](key:SelectAll) wählt alle Objekte aus.
- **Lasso**, **Polygonauswahl** und **Linienauswahl** (Digitalisieren >
  Auswählen) wählen mit einer Linie aus, die Sie zeichnen: die Objekte in
  einer Freihandlinie, in einem Polygon oder die Objekte, die eine Linie
  kreuzt.
- **Bearbeiten > Auswählen** wählt **Nach Farbe** oder **Nach Art** aus,
  und **Am Stichcursor**.
- Ein Klick auf ein Objekt einer Gruppe wählt die ganze Gruppe aus.

## Die Auswahl verschieben und ändern

- Ziehen Sie die Auswahl, um sie zu verschieben. Die Eckgriffe skalieren
  sie; der runde Griff dreht sie. Beim Skalieren bleibt die Mitte an ihrem
  Platz (das kleine Kreuz); **Objekteigenschaften > Position und Größe >
  Skalieren von** legt einen anderen Punkt fest. **Alt** beim Ziehen eines
  Griffs: von der gegenüberliegenden Seite.
- Geben Sie die Position (**X**, **Y**) und die Größe (**W**, **H**) in der
  Leiste unter dem Menüband ein. Das Schloss behält das Seitenverhältnis
  bei.
- Doppelklicken Sie auf eine Füllung, einen Satin oder eine Linie, um die
  Knoten zu ändern (Werkzeug Umformen); **Esc** geht zurück. Doppelklicken
  Sie auf einen Schriftzug, um den Text zu ändern.
- Die Pfeiltasten verschieben die Auswahl ein wenig. **Umschalt** und eine
  Pfeiltaste verschieben sie mehr. Die Optionen legen die Abstände fest.
- **Objekteigenschaften > Position und Größe** legt die Stelle, die Breite
  und die Höhe als Zahlen fest. **Proportionen beibehalten** behält die
  Form. **Neigen** neigt die Auswahl: ↔ bewegt die Oberkante nach rechts,
  ↕ bewegt die rechte Seite nach unten (Grad).
- [H](key:MirrorH) und [V](key:MirrorV) spiegeln die Auswahl; [Strg+R](key:RotateCw) dreht sie um 90°. Siehe
  [Anordnen und die Stickreihenfolge](arranging) für alle Arten, zu
  drehen, auszurichten und zu kopieren.
- Klicken Sie mit der rechten Maustaste auf die Auswahl, um ein Menü mit
  den Befehlen zum Bearbeiten und Anordnen zu bekommen.

## Ausblenden und zeigen

- [Alt+V](key:HideSelected) blendet die ausgewählten Objekte auf dem Bildschirm aus, damit
  Sie sehen, was darunter ist. Sie werden trotzdem gestickt. [Alt+V](key:HideSelected) ohne
  Auswahl zeigt wieder alle Objekte. In der Reihenfolge hat ein
  ausgeblendetes Objekt ein durchgestrichenes Auge: Klicken Sie auf das
  Auge, oder wählen Sie das Objekt aus und drücken Sie [Alt+V](key:HideSelected), um es wieder
  zu zeigen. Solange Objekte ausgeblendet sind, hat das Objektmenü
  (Rechtsklick) **Alle zeigen**.
- **Ansicht > Filter** zeigt nur einige Objekte: **Nur diese Farben**,
  **Andere ausblenden** und **Farben zeigen** (eine Liste mit einem
  Kästchen für jede Farbe). **Alle zeigen** zeigt wieder alles.
- **Ansicht > Zeigen** schaltet die Teile des Bilds ein und aus: die
  Umrisse der Objekte (**Grafik**), die **Stiche**, die **Garnansicht**,
  die **Sprünge**, die **Einstichpunkte**, die Symbole **Fadenschnitte und
  Farben**, den **Applikationsstoff**, die **Vektoren** und die
  **Dichtekarte**.
  Diese Auswahl bleibt für den nächsten Start.

## Raster, Lineale und Hilfslinien

- **Ansicht > Raster** zeigt ein Raster. Die Optionen legen den Abstand und
  eine Hauptlinie fest.
- **Ansicht > Lineale** zeigt Lineale oben und links. Ziehen Sie von einem
  Lineal, um eine Hilfslinie zu erstellen. Jede Hilfslinie hat eine Marke
  auf ihrem Lineal: Ziehen Sie die Marke, um die Hilfslinie zu
  verschieben, und ziehen Sie sie aus der Arbeitsfläche, um die
  Hilfslinie zu löschen. Mit dem Auswahlwerkzeug können Sie auch eine
  Hilfslinie ziehen und sie auf einem Lineal ablegen, um sie zu löschen.
  Klicken Sie mit der rechten Maustaste auf ein Lineal (auf einem
  Touchscreen: halten Sie es gedrückt) für sein Menü: **Hilfslinie bei …
  hinzufügen** an dieser Stelle, **Konstruktionslinie**,
  **Konstruktionspunkt** und **Hilfslinien entfernen**.
- Die Lineale, das Raster und die Felder X und Y zählen von der
  Rahmenmitte. **Ansicht > Nullpunkt zur Auswahl** verschiebt diesen Nullpunkt
  zu den gewählten Objekten, oder ziehen Sie aus der Ecke, in der sich die
  Lineale treffen, zu einer Stelle auf der Arbeitsfläche. Ein Doppelklick
  auf die Ecke setzt den Nullpunkt zurück. Das Design behält seinen
  Nullpunkt.
- **Ansicht > Fadenkreuz** zeigt zwei Linien durch den Zeiger. Daneben
  sind **Nur in X einrasten**, **Nur in Y einrasten** und
  **Am Rand scrollen**.
- Doppelklicken Sie eine Marke (oder mit dem Auswahlwerkzeug eine
  Hilfslinie), um die Stelle der Hilfslinie von der Rahmenmitte aus
  einzugeben.
- Klicken Sie eine Marke (oder mit dem Auswahlwerkzeug eine Hilfslinie
  oder eine Konstruktionsmarke) mit der rechten Maustaste an, um ihr Menü
  zu öffnen: **Position…**, **Zur Rahmenmitte**, **Farbe**,
  **Gestrichelt** (sonst durchgehend), **Gesperrt** (Ziehen bewegt sie
  nicht), **Duplizieren** (eine Kopie einen Rasterschritt entfernt) und
  **Löschen**.
- **Ansicht > Konstruktionslinie** zeichnet eine gestrichelte Hilfslinie
  durch zwei Punkte, in jedem Winkel (Umschalt: Schritte von 15°).
  **Ansicht > Konstruktionspunkt** setzt einen Hilfspunkt. Sie werden
  nicht gestickt.
- **Hilfslinien entfernen** entfernt alle Hilfslinien,
  Konstruktionslinien und Konstruktionspunkte.
- **Am Raster einrasten**, **An Hilfslinien einrasten** und **An Objekten
  einrasten** lassen Punkte und Verschiebungen auf das Raster, auf die
  Hilfslinien oder auf andere Objekte gehen. Mit **An Hilfslinien
  einrasten** gehen Punkte auch auf die Konstruktionslinien und -punkte
  und auf die Stellen, wo sie die Hilfslinien und einander kreuzen. Mit
  **An Objekten einrasten** gehen Punkte auf die Knoten, die
  Mittelpunkte, die Mitten und die Kanten anderer Objekte.
- **Ansicht > Messen** misst einen Abstand und einen Winkel. Ziehen Sie.

## Befehlsfenster

Die Fenster der Befehle (zum Beispiel Rand, Konturen, Schrift, Monogramm
und Stoff) docken an einer Ecke der Arbeitsfläche an, wie in
CAD-Programmen:

- Ein Befehlsfenster öffnet sich angedockt an der oberen linken Ecke der
  Arbeitsfläche.
- Ziehen Sie es an seinem Titel oder an einer leeren Stelle darin. Lassen
  Sie es nahe einer Ecke der Arbeitsfläche los: Es dockt an dieser Ecke
  an. Lassen Sie es an einer anderen Stelle los: Es bleibt dort.
- Ein angedocktes Fenster bleibt an seiner Ecke, wenn die Arbeitsfläche
  ihre Größe ändert, zum Beispiel wenn sich ein Bereich öffnet.
- Zwei Fenster an einer Ecke liegen untereinander.

## Der Arbeitsbereich

- **Reihenfolge** ist eine Spalte links von der Arbeitsfläche und
  **Objekteigenschaften** eine Spalte rechts davon. Die anderen Bereiche
  sind Symbole auf den schmalen Leisten am linken und rechten Rand des
  Fensters. Klicken Sie auf ein Symbol, um seinen Bereich über der
  Arbeitsfläche zu öffnen; klicken Sie wieder auf das Symbol oder auf die
  Arbeitsfläche, um ihn zu schließen. Die Nadel oben im Bereich hält ihn als
  Tab der Spalte seiner Seite offen, und das × dieses Tabs legt ihn zurück
  in seine Leiste. Ziehen Sie den inneren Rand eines offenen Bereichs, um
  ihn breiter zu machen. Ein Rechtsklick auf eine Leiste blendet die Namen
  unter den Symbolen aus oder ein.
- **Ansicht > Bereiche** öffnet und schließt jeden Bereich:
  Objekteigenschaften, Stile, Designinfo, Clipart, Reihenfolge, Garne,
  Stichliste, Exporte und Bibliothek. **Bereiche zurücksetzen** (dort und
  in den Optionen) setzt alle Bereiche wieder an ihre Stellen und öffnet
  die geschlossenen.
- Ziehen Sie den Tab eines Bereichs, um ihn an eine andere Stelle oder
  neben einen anderen Bereich zu setzen.
- **Ansicht > Dunkler Modus** wechselt zwischen hellen und dunklen
  Bereichen.
- **Ansicht > Optionen** hat die anderen Einstellungen des Arbeitsbereichs.
  Siehe [Optionen](options).

## Der Stich-Player und der Stichcursor

Siehe [Ein Design prüfen](checking): Der Player zeigt, wie die Maschine
das Design stickt, und der Stichcursor markiert einen Stich.

## Touchscreens

Das Programm arbeitet mit den Fingern auf einem Touchscreen (einem Tablet
oder einem Computer mit Touchscreen). Nach der ersten Berührung:

- Tippen Sie für einen Klick. Halten Sie gedrückt für das Menü eines
  Rechtsklicks.
- Legen Sie zwei Finger auf die Arbeitsfläche, um die Ansicht zu
  verschieben, und ziehen Sie sie zusammen oder auseinander, um zu
  zoomen. Solange zwei Finger auf der Arbeitsfläche sind, machen die
  Werkzeuge nichts.
- Die Griffe der Auswahl sind größer, und der Drehgriff ist weiter über
  dem Rahmen. Ein Tippen nimmt den nächsten Punkt, Griff oder die nächste
  Linie am Finger.
- Eine Leiste unten auf der Arbeitsfläche hat die Tasten der
  Zeichenwerkzeuge: **Weiter** oder **Fertig**, **Punkt entfernen**,
  **Abbrechen** und **Fertig**, das zu **Auswählen** zurückgeht. Nach
  einem Objekt geht das Werkzeug zu **Auswählen** zurück; die
  Linienwerkzeuge bleiben an, bis Sie auf **Fertig** tippen. Im
  Skizzenmodus hat die Leiste **Länge** und **Maß hinzufügen** für das
  Werkzeug Maß, und **Fertig** und **Abbrechen**, solange eine Linie oder
  ein Spline Punkte hat.
- Die Linie zwischen zwei Leisten ist für einen Finger breiter. Die
  Schaltfläche am rechten Rand der Arbeitsfläche (auch mit einer Maus)
  blendet die Seitenleisten aus und wieder ein.
- In einem Fenster, das schmaler als 700 Punkte und höher als breit ist,
  sind die Seitenleisten unter der Arbeitsfläche. Wischen Sie über die
  Zeile der Menüband-Tabs, um die anderen Tabs zu sehen.
