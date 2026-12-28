---
id: own-lessons
title: Eine eigene Lektion schreiben
group: reference
keywords: eigene lektion, lektion schreiben, unterricht, schulung, einarbeitung, betrieb, neue leute, kurs, emblesson, lektion teilen, lektion importieren
---
# Eine eigene Lektion schreiben

Ein Betrieb kann Lektionen für seine Leute schreiben: wie Sie Ihr
Kappenabzeichen machen oder einen Auftrag vorbereiten. Eine Lektion ist eine
Textdatei mit der Endung `.emblesson`. Sie arbeitet wie die Lektionen des
Programms: Sie zeigt einen Schritt nach dem anderen, markiert, was Sie
anklicken, und prüft das Design.

## Lektionen hinzufügen und teilen

- Um eine Lektion hinzuzufügen, verwenden Sie **Meine Ressourcen**, dann
  **Importieren** bei **Lektionen**. Sie steht dann in [Alle
  Anleitungen](tutorials) unter „Eigene Lektionen“.
- **Exportieren** schreibt dort alle Ihre Lektionen in eine Zip-Datei für die
  anderen Computer des Betriebs.

## Ein Beispiel

Schreiben Sie diesen Text mit einem Texteditor (zum Beispiel dem Editor von
Windows), und speichern Sie ihn als `gold-dot.emblesson`. (Wählen Sie im
Editor vorher bei **Dateityp** die Zeile **Alle Dateien**: Dann bekommt der
Name kein `.txt` am Ende.)

```
title = "A gold dot with a border"
minutes = 5
text = """
Our first badge, for new people in the shop.

## Draw the dot

1. Click **Ellipse**.
2. Drag from corner to corner. Hold Ctrl to get a circle.

## Add the border

1. Click the dot with the **Select** tool.
2. Click **Border**. The window shows the settings of the border.
"""

[[step]]
item = ["Draw the dot", 1]
open = "first-steps"

[[step]]
command = "Digitize > Basic Shapes > Ellipse"

[[step]]
item = ["Draw the dot", 2]
drag = [[-30.0, -30.0], [30.0, 30.0]]
holding = ["ctrl"]
expect = { objects = 1 }

[[step]]
item = ["Add the border", 1]
command = "Digitize > Select > Select"

[[step]]
click = [0.0, 0.0]
expect = { selected = 1 }

[[step]]
item = ["Add the border", 2]
command = "Digitize > Decorate > Border"
expect = { window = "Border" }
```

## Die Teile einer Lektion

- `text` ist, was der Benutzer liest. Jede Zeile mit `##` beginnt einen
  Abschnitt, und die nummerierten Punkte sind die Schritte. Zwei Sterne auf
  jeder Seite machen ein Wort fett.
- `[[step]]` ist eine Sache, die der Benutzer tut. `item` sagt, zu welchem
  nummerierten Punkt sie gehört: der Abschnitt und die Nummer.
- Die Namen von Tabs, Befehlen, Schaltflächen und Fenstern sind die
  englischen Namen. Die Lektion findet sie in jeder Sprache des Programms.
- Punkte auf der Arbeitsfläche sind in mm von der Mitte: nach rechts und
  nach unten.
- `expect` ist die Prüfung: Die Lektion geht weiter, wenn das Design so ist.

| Schritt | Was der Benutzer tut |
|---|---|
| `open` | Öffnet ein Startdesign des Programms. |
| `command` | Klickt einen Befehl an: „Tab > Panel > Command“. |
| `click`, `clicks`, `drag` | Klickt oder zieht auf der Arbeitsfläche. |
| `thread` | Klickt ein Garn des Designs an. |
| `button`, `field`, `type`, `set`, `choose` | Arbeitet in einem Fenster: Schaltfläche, Textfeld, Text, Wert, Liste. |
| `key`, `close` | Drückt Eingabe, Esc, Entf oder Tab, oder schließt ein Fenster. |

Die Prüfungen von `expect` sind `objects`, `selected`, `kinds`, `threads`,
`colors`, `holes`, `window`, `on`, `fabric` und `shows`.

## Was eine Lektion nicht kann

Eine Lektion kann von einer anderen Person kommen, deshalb kann sie nur
wenig: Sie markiert und prüft, und Sie tun jeden Schritt. Sie kann keine
Dateien schreiben, nichts senden, keine Skripte starten und Ihre Optionen
nicht ändern, und sie hat kein **Für mich ausführen**. Wenn eine Datei nicht
richtig ist, nennt der Import den Schritt und den Grund.
