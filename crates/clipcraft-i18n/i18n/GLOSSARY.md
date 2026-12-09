# Translation glossary (Spanish, German, French)

Clipboard-manager words are not invented here. People who use Maccy or Clipy already know
them, so ClipCraft uses the same ones where the meaning matches. Sources, both MIT licensed:

* Maccy, <https://github.com/p0deje/Maccy>: `Maccy/<lang>.lproj/Localizable.strings` and
  `Maccy/Settings/<lang>.lproj/*.strings` for `es`, `de`, `fr` (read 2026-12-06).
* Clipy, <https://github.com/Clipy/Clipy>: `Clipy/Resources/Localizable.xcstrings` and
  `Settings.xcstrings` (it has `de`, not `es` or `fr`).

Only single words and short stock phrases ("Clear history", "Paste automatically") were taken
over; where ClipCraft's own sentence is longer, it is ClipCraft's own. See "Credits" in
`crates/clipcraft-i18n/i18n/README.md`.

ClipCraft's own tone is plain and short: no jokes, no exclamation marks, informal address in
the way Maccy does it (Spanish *tú*, German *du*, French *vous*), because the buttons and
settings talk to one person.

## Words kept in English in every language

`ClipCraft`, `Snippets`, `Secrets` (the names of two screens and what they hold; the owner's
decision of 2026-11-25 for Portuguese, #23, applied to all languages), key names
(`Ctrl`, `Alt`, `Shift`, `Enter`, `esc`, `Option`, `Command`), file formats and `py`-style
language badges. Gender: Spanish *el snippet*, *el secret*; French *un snippet*, *un secret*;
German *das Snippet*, *das Secret* (plural *die Snippets*, *die Secrets*).

## Terms

| English | Spanish | German | French | Source |
|---|---|---|---|---|
| clipboard | portapapeles | Zwischenablage | presse-papiers | Maccy es/de/fr, Clipy de |
| history | historial | Verlauf | historique | Maccy, Clipy |
| copy | copiar | kopieren | copier | Maccy |
| paste | pegar | einfügen | coller | Maccy |
| paste without formatting | pegar sin formato | ohne Formatierung einfügen | coller sans formatage | Maccy |
| paste automatically | pegar automáticamente | automatisch einfügen | coller automatiquement | Maccy |
| pin / pinned | anclar / anclado | anheften / angeheftet | épingler / épinglé | Maccy |
| unpin | desanclar | lösen (Maccy), "nicht mehr anheften" in a sentence | détacher | Maccy |
| delete (one item) | eliminar | löschen | supprimer | Maccy |
| clear (the history) | limpiar / borrar el historial | Verlauf löschen | effacer l'historique | Maccy, Clipy de |
| clear all | limpiar todo | alle löschen | tout supprimer | Maccy |
| search | buscar / búsqueda | Suche / suchen | recherche / rechercher | Maccy |
| preview | vista previa | Vorschau | aperçu | Maccy |
| settings | Configuración (the section), preferencias (in general) | Einstellungen | préférences | Maccy es/fr (macOS-style "preferences"), de |
| general | general | Allgemein | général | Maccy |
| appearance | apariencia | Erscheinungsbild | apparence | Maccy |
| advanced | avanzado | Erweitert | avancé | Maccy |
| about | acerca de | Über | à propos | Maccy |
| quit | salir | beenden | quitter | Maccy |
| cancel | cancelar | abbrechen | annuler | Maccy |
| launch at login | abrir al iniciar sesión | beim Anmelden starten | lancer au démarrage | Maccy, Clipy de |
| ignore (apps, types) | ignorar | ignorieren (Clipy de: ausschließen) | ignorer | Maccy, Clipy |
| Exclusions (the section; "Exclude apps" until 0.13) | qué ignorar | Ignorieren | à ignorer | the ignore word of Maccy and Clipy |
| menu bar | barra de menús | Menüleiste | barre des menus | Maccy |
| menu bar icon | icono de la barra de menús | Menüleistensymbol | icône du menu | Maccy |
| pop-up | ventana emergente | Popup-Fenster | fenêtre / popup | Maccy |
| shortcut | atajo | Tastenkürzel | raccourci | Clipy de, Maccy |
| image(s) / text / files | imagen(es) / texto / archivos | Bild(er) / Text / Dateien | image(s) / texte / fichiers | Maccy |
| regular expressions | expresiones regulares | reguläre Ausdrücke | expressions régulières | Maccy |
| exact / fuzzy / mixed (search) | exacta / aproximada / mezclada | exakt / fuzzy / gemischt | exacte / approximative / mixte | Maccy |
| active screen | pantalla activa | aktiver Bildschirm | écran actif | Maccy |
| size on disk | tamaño | Größe | taille | Maccy |
| updates / check for updates | actualizaciones / buscar actualizaciones | Updates / nach Updates suchen | mises à jour / vérifier les mises à jour | Maccy, Clipy |
| universal clipboard | portapapeles universal | universelle Zwischenablage | presse-papiers universel | Clipy de |
| accessibility | accesibilidad | Bedienungshilfen (macOS) | accessibilité | macOS names |
| privacy | privacidad | Datenschutz | confidentialité | Maccy |
| reset | restablecer | zurücksetzen | réinitialiser | Maccy |
| restore (from a backup; never the word for reset, #260) | restaurar | wiederherstellen | restaurer | ClipCraft |
| AI tools (the Settings section) | herramientas de IA | KI-Werkzeuge | outils d’IA | ClipCraft |
| rule (a sensitive-text rule) / catalogue / AI only | regla / catálogo / solo IA | Regel / Katalog / nur KI | règle / catalogue / IA seulement | ClipCraft |
| temporary (an item that removes itself) | temporal | temporär | temporaire | ClipCraft |

When a macOS or Windows setting is named (System Settings, Accessibility, Privacy), use the
name that system shows in that language.

## Layout

The window can be as narrow as 480 points and buttons sit in one row. Prefer the shorter of two
good words ("Löschen", not "Eintrag löschen", where the context is clear). German compounds are
fine; long phrases in buttons, tabs and badges are not.
