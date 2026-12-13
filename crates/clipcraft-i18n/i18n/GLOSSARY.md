# Translation glossary (Spanish, German, French, Italian, Dutch)

Clipboard-manager words are not invented here. People who use Maccy or Clipy already know
them, so ClipCraft uses the same ones where the meaning matches. Sources, both MIT licensed:

* Maccy, <https://github.com/p0deje/Maccy>: `Maccy/<lang>.lproj/Localizable.strings` and
  `Maccy/Settings/<lang>.lproj/*.strings` for `es`, `de`, `fr` (read 2026-12-06), and for `it`
  and `nl` (read 2026-12-13).
* Clipy, <https://github.com/Clipy/Clipy>: `Clipy/Resources/Localizable.xcstrings` and
  `Settings.xcstrings` (it has `de` and `it`, not `es`, `fr` or `nl`).

Only single words and short stock phrases ("Clear history", "Paste automatically") were taken
over; where ClipCraft's own sentence is longer, it is ClipCraft's own. See "Credits" in
`crates/clipcraft-i18n/i18n/README.md`.

ClipCraft's own tone is plain and short: no jokes, no exclamation marks, informal address in
the way Maccy does it (Spanish *tú*, German *du*, French *vous*, Italian *tu*, Dutch *je*), because the buttons and
settings talk to one person.

## Words kept in English in every language

`ClipCraft`, `Snippets`, `Secrets` (the names of two screens and what they hold; the owner's
decision of 2026-11-25 for Portuguese, #23, applied to all languages), key names
(`Ctrl`, `Alt`, `Shift`, `Enter`, `esc`, `Option`, `Command`), file formats and `py`-style
language badges. Gender: Spanish *el snippet*, *el secret*; French *un snippet*, *un secret*;
German *das Snippet*, *das Secret* (plural *die Snippets*, *die Secrets*); Italian *lo snippet*,
*il secret* (plural *gli snippet*, *i secret*, no plural *s*); Dutch *de snippet*, *het secret*
(plural *snippets*, *secrets*).

## Terms

| English | Spanish | German | French | Italian | Dutch | Source |
|---|---|---|---|---|---|---|
| clipboard | portapapeles | Zwischenablage | presse-papiers | appunti | klembord | Maccy es/de/fr, Clipy de; Maccy it/nl, Clipy it |
| history | historial | Verlauf | historique | cronologia | geschiedenis | Maccy, Clipy; Clipy it, Maccy nl |
| copy | copiar | kopieren | copier | copiare | kopiëren | Maccy |
| paste | pegar | einfügen | coller | incollare | plakken | Maccy |
| paste without formatting | pegar sin formato | ohne Formatierung einfügen | coller sans formatage | incolla senza formattazione | plakken zonder opmaak | Maccy |
| paste automatically | pegar automáticamente | automatisch einfügen | coller automatiquement | incolla automaticamente | automatisch plakken | Maccy; Maccy, Clipy it |
| pin / pinned | anclar / anclado | anheften / angeheftet | épingler / épinglé | bloccare / bloccato | vastmaken / vastgemaakt | Maccy |
| unpin | desanclar | lösen (Maccy), "nicht mehr anheften" in a sentence | détacher | sbloccare | losmaken | Maccy; Maccy it |
| delete (one item) | eliminar | löschen | supprimer | eliminare | verwijderen | Maccy |
| clear (the history) | limpiar / borrar el historial | Verlauf löschen | effacer l'historique | cancellare la cronologia | geschiedenis wissen | Maccy, Clipy de; Maccy, Clipy it |
| clear all | limpiar todo | alle löschen | tout supprimer | cancella tutto | alles wissen | Maccy; Maccy nl, Clipy it |
| search | buscar / búsqueda | Suche / suchen | recherche / rechercher | ricerca / cercare | zoeken | Maccy |
| preview | vista previa | Vorschau | aperçu | anteprima | voorbeeld | Maccy |
| settings | Configuración (the section), preferencias (in general) | Einstellungen | préférences | Impostazioni | Instellingen | Maccy es/fr (macOS-style "preferences"), de; Clipy it, macOS names |
| general | general | Allgemein | général | Generali | Algemeen | Maccy |
| appearance | apariencia | Erscheinungsbild | apparence | Aspetto | Weergave | Maccy |
| advanced | avanzado | Erweitert | avancé | Avanzate | Geavanceerd | Maccy |
| about | acerca de | Über | à propos | Informazioni | Over | Maccy |
| quit | salir | beenden | quitter | chiudere | afsluiten | Maccy |
| cancel | cancelar | abbrechen | annuler | annullare | annuleren | Maccy |
| launch at login | abrir al iniciar sesión | beim Anmelden starten | lancer au démarrage | avviare al login | starten bij inloggen | Maccy, Clipy de; Maccy, Clipy it |
| ignore (apps, types) | ignorar | ignorieren (Clipy de: ausschließen) | ignorer | ignorare | negeren | Maccy, Clipy |
| Exclusions (the section; "Exclude apps" until 0.13) | qué ignorar | Ignorieren | à ignorer | da ignorare | negeren | the ignore word of Maccy and Clipy |
| menu bar | barra de menús | Menüleiste | barre des menus | barra dei menu | menubalk | Maccy; Maccy, Clipy it |
| menu bar icon | icono de la barra de menús | Menüleistensymbol | icône du menu | icona nella barra dei menu | menubalkpictogram | Maccy; Clipy it |
| pop-up | ventana emergente | Popup-Fenster | fenêtre / popup | popup | pop-up | Maccy |
| shortcut | atajo | Tastenkürzel | raccourci | scorciatoia | sneltoets | Clipy de, Maccy; Clipy it, Maccy nl |
| image(s) / text / files | imagen(es) / texto / archivos | Bild(er) / Text / Dateien | image(s) / texte / fichiers | immagine/i / testo / file | afbeelding(en) / tekst / bestanden | Maccy |
| regular expressions | expresiones regulares | reguläre Ausdrücke | expressions régulières | espressioni regolari | reguliere expressies | Maccy |
| exact / fuzzy / mixed (search) | exacta / aproximada / mezclada | exakt / fuzzy / gemischt | exacte / approximative / mixte | esatta / approssimata / mista | exact / vaag / gemengd | Maccy |
| active screen | pantalla activa | aktiver Bildschirm | écran actif | schermo attivo | actief scherm | Maccy |
| size on disk | tamaño | Größe | taille | dimensione | grootte | Maccy |
| updates / check for updates | actualizaciones / buscar actualizaciones | Updates / nach Updates suchen | mises à jour / vérifier les mises à jour | aggiornamenti / verifica aggiornamenti | updates / controleren op updates | Maccy, Clipy; Maccy, Clipy it |
| universal clipboard | portapapeles universal | universelle Zwischenablage | presse-papiers universel | Appunti universali | universeel klembord | Clipy de; Clipy it |
| accessibility | accesibilidad | Bedienungshilfen (macOS) | accessibilité | Accessibilità | Toegankelijkheid | macOS names |
| privacy | privacidad | Datenschutz | confidentialité | privacy | privacy | Maccy |
| reset | restablecer | zurücksetzen | réinitialiser | reimpostare | terugzetten | Maccy; Maccy nl |
| restore (from a backup; never the word for reset, #260) | restaurar | wiederherstellen | restaurer | ripristinare | herstellen | ClipCraft |
| AI tools (the Settings section) | herramientas de IA | KI-Werkzeuge | outils d’IA | strumenti IA | AI-tools | ClipCraft |
| rule (a sensitive-text rule) / catalogue / AI only | regla / catálogo / solo IA | Regel / Katalog / nur KI | règle / catalogue / IA seulement | regola / catalogo / solo IA | regel / catalogus / alleen AI | ClipCraft |
| temporary (an item that removes itself) | temporal | temporär | temporaire | temporaneo | tijdelijk | ClipCraft |

When a macOS or Windows setting is named (System Settings, Accessibility, Privacy), use the
name that system shows in that language.

## Layout

The window can be as narrow as 480 points and buttons sit in one row. Prefer the shorter of two
good words ("Löschen", not "Eintrag löschen", where the context is clear). German compounds are
fine; long phrases in buttons, tabs and badges are not. Italian runs about a fifth longer than
English and Dutch compounds are long: "Elimina", not "Elimina elemento"; a Dutch compound
("klembordgeschiedenis") is fine, a long phrase in a button is not.

## Italian and Dutch

* Italian: *tu*, imperatives in the second person singular ("Scegli", "Aggiungi", never
  "Scelga"). "Appunti" is plural ("gli appunti"); "Cronologia" for History. History entries
  are "elementi" (*voce* is a menu entry). Pinned is "bloccato", as Maccy has it. Plural: 1
  takes the singular, 0 the plural ("0 righe"), as in English.
* Dutch: *je* and *jouw*, imperatives with the bare stem ("Kies", "Voeg toe", never "U").
  Entries are "items" (a loan word Maccy uses). Compounds are written as one word
  ("klembordgeschiedenis", "zoekveld", "menubalk"). Plural: 1 takes the singular, 0 the plural
  ("0 regels"), as in English.
