# Translation glossary (Spanish, German, French, Italian, Dutch, Polish, Turkish, Swedish)

Clipboard-manager words are not invented here. People who use Maccy or Clipy already know
them, so ClipCraft uses the same ones where the meaning matches. Sources, both MIT licensed:

* Maccy, <https://github.com/p0deje/Maccy>: `Maccy/<lang>.lproj/Localizable.strings` and
  `Maccy/Settings/<lang>.lproj/*.strings` for `es`, `de`, `fr` (read 2026-12-06), for `it`
  and `nl` (read 2026-12-13), and for `pl`, `tr` and `sv` (read 2026-12-13; the Swedish files
  are mostly empty, so most Swedish words are ClipCraft's own).
* Clipy, <https://github.com/Clipy/Clipy>: `Clipy/Resources/Localizable.xcstrings` and
  `Settings.xcstrings` (it has `de` and `it`, not `es`, `fr` or `nl`).

Only single words and short stock phrases ("Clear history", "Paste automatically") were taken
over; where ClipCraft's own sentence is longer, it is ClipCraft's own. See "Credits" in
`crates/clipcraft-i18n/i18n/README.md`.

ClipCraft's own tone is plain and short: no jokes, no exclamation marks, informal address in
the way Maccy does it (Spanish *tú*, German *du*, French *vous*, Italian *tu*, Dutch *je*), because the buttons and
settings talk to one person. Polish uses *ty* ("Możesz", "Wybierz"), Turkish *sen* ("yapabilirsin",
"Seç"; Maccy's Turkish files say *siz*, ClipCraft does not) and Swedish *du* ("du kan", "Välj").

## Words kept in English in every language

`ClipCraft`, `Snippets`, `Secrets` (the names of two screens and what they hold; the owner's
decision of 2026-11-25 for Portuguese, #23, applied to all languages), key names
(`Ctrl`, `Alt`, `Shift`, `Enter`, `esc`, `Option`, `Command`), file formats and `py`-style
language badges. Gender: Spanish *el snippet*, *el secret*; French *un snippet*, *un secret*;
German *das Snippet*, *das Secret* (plural *die Snippets*, *die Secrets*); Italian *lo snippet*,
*il secret* (plural *gli snippet*, *i secret*, no plural *s*); Dutch *de snippet*, *het secret*
(plural *snippets*, *secrets*); Polish *snippet*, *secret* (masculine, plural *snippety*, *secrety*,
genitive plural *snippetów*, *secretów*); Turkish *snippet*, *secret* with no plural after a number
(*3 snippet*); Swedish *ett snippet*, *en secret* (plural *snippets*, *secrets*).

## Terms

| English | Spanish | German | French | Italian | Dutch | Polish | Turkish | Swedish | Source |
|---|---|---|---|---|---|---|---|---|---|
| clipboard | portapapeles | Zwischenablage | presse-papiers | appunti | klembord | schowek | pano | urklipp | Maccy es/de/fr, Clipy de; Maccy it/nl, Clipy it; Maccy pl, tr, sv |
| history | historial | Verlauf | historique | cronologia | geschiedenis | historia | geçmiş | historik | Maccy, Clipy; Clipy it, Maccy nl; Maccy pl, tr, sv |
| copy | copiar | kopieren | copier | copiare | kopiëren | kopiuj | kopyala | kopiera | Maccy; Maccy pl, tr, sv |
| paste | pegar | einfügen | coller | incollare | plakken | wklej | yapıştır | klistra in | Maccy; Maccy pl, tr, sv |
| paste without formatting | pegar sin formato | ohne Formatierung einfügen | coller sans formatage | incolla senza formattazione | plakken zonder opmaak | wklej bez formatowania | biçimlendirme olmadan yapıştır | klistra in utan formatering | Maccy; Maccy pl, tr, sv |
| paste automatically | pegar automáticamente | automatisch einfügen | coller automatiquement | incolla automaticamente | automatisch plakken | wklej automatycznie | otomatik yapıştır | klistra in automatiskt | Maccy; Maccy, Clipy it; Maccy pl, tr, sv |
| pin / pinned | anclar / anclado | anheften / angeheftet | épingler / épinglé | bloccare / bloccato | vastmaken / vastgemaakt | przypnij / przypięty | sabitle / sabitlenmiş (Maccy tr also says "iğnele") | fäst / fäst | Maccy; Maccy pl, tr, sv |
| unpin | desanclar | lösen (Maccy), "nicht mehr anheften" in a sentence | détacher | sbloccare | losmaken | odepnij | sabitlemeyi kaldır | lossa | Maccy; Maccy it; Maccy pl, tr, sv |
| delete (one item) | eliminar | löschen | supprimer | eliminare | verwijderen | usuń | sil | radera ("ta bort" takes an item out of a list) | Maccy; Maccy pl, tr, sv |
| clear (the history) | limpiar / borrar el historial | Verlauf löschen | effacer l'historique | cancellare la cronologia | geschiedenis wissen | wyczyść historię | geçmişi temizle | rensa historik | Maccy, Clipy de; Maccy, Clipy it; Maccy pl, tr, sv |
| clear all | limpiar todo | alle löschen | tout supprimer | cancella tutto | alles wissen | wyczyść wszystkie | hepsini temizle | rensa allt | Maccy; Maccy nl, Clipy it; Maccy pl, tr |
| search | buscar / búsqueda | Suche / suchen | recherche / rechercher | ricerca / cercare | zoeken | wyszukiwanie / szukaj | arama / ara | sökning / sök | Maccy; Maccy pl, tr, sv |
| preview | vista previa | Vorschau | aperçu | anteprima | voorbeeld | podgląd | önizleme | förhandsvisning | Maccy; Maccy pl, tr, sv |
| settings | Configuración (the section), preferencias (in general) | Einstellungen | préférences | Impostazioni | Instellingen | Ustawienia | Ayarlar (Maccy tr: "Tercihler") | Inställningar | Maccy es/fr (macOS-style "preferences"), de; Clipy it, macOS names; Maccy pl; macOS names |
| general | general | Allgemein | général | Generali | Algemeen | Ogólne | Genel | Allmänt | Maccy; Maccy pl, tr, sv |
| appearance | apariencia | Erscheinungsbild | apparence | Aspetto | Weergave | Wygląd | Görünüm (Maccy tr: "Görünüş") | Utseende | Maccy; Maccy pl, tr |
| advanced | avanzado | Erweitert | avancé | Avanzate | Geavanceerd | Zaawansowane | Gelişmiş | Avancerat | Maccy; Maccy pl, tr, sv |
| about | acerca de | Über | à propos | Informazioni | Over | O aplikacji | Hakkında | Om | Maccy; Maccy pl, tr, sv |
| quit | salir | beenden | quitter | chiudere | afsluiten | wyjdź | çık | avsluta | Maccy; Maccy pl, tr, sv |
| cancel | cancelar | abbrechen | annuler | annullare | annuleren | anuluj | iptal | avbryt | Maccy; Maccy pl, tr, sv |
| launch at login | abrir al iniciar sesión | beim Anmelden starten | lancer au démarrage | avviare al login | starten bij inloggen | uruchom przy logowaniu | girişte başlat | starta vid inloggning | Maccy, Clipy de; Maccy, Clipy it; Maccy pl, tr, sv |
| ignore (apps, types) | ignorar | ignorieren (Clipy de: ausschließen) | ignorer | ignorare | negeren | ignoruj | yok say | ignorera | Maccy, Clipy; Maccy pl, tr, sv |
| Exclusions (the section; "Exclude apps" until 0.13) | qué ignorar | Ignorieren | à ignorer | da ignorare | negeren | Ignorowane | Hariç tutma | Ignorera | the ignore word of Maccy and Clipy; the ignore word of Maccy; ClipCraft |
| menu bar | barra de menús | Menüleiste | barre des menus | barra dei menu | menubalk | pasek menu | menü çubuğu | menyrad | Maccy; Maccy, Clipy it; Maccy tr; ClipCraft |
| menu bar icon | icono de la barra de menús | Menüleistensymbol | icône du menu | icona nella barra dei menu | menubalkpictogram | ikona menu | menü simgesi | menyradsikon | Maccy; Clipy it; Maccy pl, tr; ClipCraft |
| pop-up | ventana emergente | Popup-Fenster | fenêtre / popup | popup | pop-up | okienko | açılır pencere | popup | Maccy; Maccy pl, tr; ClipCraft |
| shortcut | atajo | Tastenkürzel | raccourci | scorciatoia | sneltoets | skrót | kısayol | genväg | Clipy de, Maccy; Clipy it, Maccy nl; Maccy tr; ClipCraft |
| image(s) / text / files | imagen(es) / texto / archivos | Bild(er) / Text / Dateien | image(s) / texte / fichiers | immagine/i / testo / file | afbeelding(en) / tekst / bestanden | obraz(y) / tekst / pliki | görsel(ler) / metin / dosyalar | bild(er) / text / filer | Maccy; Maccy pl, tr, sv |
| regular expressions | expresiones regulares | reguläre Ausdrücke | expressions régulières | espressioni regolari | reguliere expressies | wyrażenia regularne | düzenli ifadeler | reguljära uttryck | Maccy; Maccy pl, tr, sv |
| exact / fuzzy / mixed (search) | exacta / aproximada / mezclada | exakt / fuzzy / gemischt | exacte / approximative / mixte | esatta / approssimata / mista | exact / vaag / gemengd | dokładne / rozmyte / mieszane | kesin / bulanık / karışık | exakt / ungefärlig / blandad | Maccy; Maccy pl, tr, sv |
| active screen | pantalla activa | aktiver Bildschirm | écran actif | schermo attivo | actief scherm | aktywny ekran | etkin ekran (Maccy tr: "aktif") | aktiv skärm | Maccy; Maccy pl, tr; ClipCraft |
| size on disk | tamaño | Größe | taille | dimensione | grootte | rozmiar | boyut | storlek | Maccy; Maccy pl, tr; ClipCraft |
| updates / check for updates | actualizaciones / buscar actualizaciones | Updates / nach Updates suchen | mises à jour / vérifier les mises à jour | aggiornamenti / verifica aggiornamenti | updates / controleren op updates | aktualizacje / sprawdź aktualizacje | güncellemeler / güncellemeleri denetle | uppdateringar / sök efter uppdateringar | Maccy, Clipy; Maccy, Clipy it; Maccy pl, tr, sv |
| universal clipboard | portapapeles universal | universelle Zwischenablage | presse-papiers universel | Appunti universali | universeel klembord | Schowek uniwersalny | Evrensel Pano | Universellt urklipp | Clipy de; Clipy it; macOS names |
| accessibility | accesibilidad | Bedienungshilfen (macOS) | accessibilité | Accessibilità | Toegankelijkheid | Dostępność | Erişilebilirlik | Hjälpmedel | macOS names; macOS names |
| privacy | privacidad | Datenschutz | confidentialité | privacy | privacy | prywatność | gizlilik | sekretess | Maccy; macOS names |
| reset | restablecer | zurücksetzen | réinitialiser | reimpostare | terugzetten | zresetuj | sıfırla | nollställ | Maccy; Maccy nl; Maccy pl, tr (sv: "återställ", kept for restore) |
| restore (from a backup; never the word for reset, #260) | restaurar | wiederherstellen | restaurer | ripristinare | herstellen | przywróć | geri yükle | återställ | ClipCraft; ClipCraft |
| AI tools (the Settings section) | herramientas de IA | KI-Werkzeuge | outils d’IA | strumenti IA | AI-tools | narzędzia AI | YZ araçları | AI-verktyg | ClipCraft; ClipCraft |
| rule (a sensitive-text rule) / catalogue / AI only | regla / catálogo / solo IA | Regel / Katalog / nur KI | règle / catalogue / IA seulement | regola / catalogo / solo IA | regel / catalogus / alleen AI | reguła / katalog / tylko AI | kural / katalog / yalnızca YZ | regel / katalog / bara AI | ClipCraft; ClipCraft |
| temporary (an item that removes itself) | temporal | temporär | temporaire | temporaneo | tijdelijk | tymczasowy | geçici | tillfällig | ClipCraft; ClipCraft |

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

## Polish, Turkish and Swedish

* Polish: *ty*, imperatives in the second person singular ("Wybierz", "Dodaj"). History entries
  are "elementy". Pinned is "przypięte" (the badge on one item: "przypięty"). "Usuń" is both
  delete and remove, because "z listy" would be wrong on a button that deletes data; reset is
  "zresetuj" and restore (from a backup) "przywróć". Plurals have three forms (1, 2 to 4, 5 and
  more), see below. Capitals: ĄĆĘŁŃÓŚŹŻ.
* Turkish: *sen*, bare imperatives ("Kaydet", "Sil"). Pin is "sabitle", never "iğnele". After a
  number the noun stays singular ("3 dosya"), so a count's singular and plural texts are the
  same. Case: Turkish has two letters i, **İ i** and **I ı**. A text in capitals is written in
  Turkish capitals ("GEÇMİŞ", not "GEÇMIŞ") in the file; no code upper-cases a translation, and
  the places that compare translated text without case use `fold`, which treats İ, I, i and ı
  as one letter. The word typed to confirm a reset stays `RESET` (plain ASCII letters, a test
  checks it in every language). ç ğ ı İ ö ş ü are always written, never replaced by c g i o s u.
* Swedish: *du*, bare imperatives ("Välj", "Lägg till"). The history's entries are "poster"
  (Maccy: "historikpost"). Pin is "fäst", unpin "lossa"; delete is "radera", "ta bort" takes
  something out of a list; reset is "nollställ" and restore (from a backup) "återställ", which
  Maccy uses for both.

### Plural forms

`tn` picks the text of a count from the language's rule (`Plural` in
`crates/clipcraft-i18n/src/lib.rs`, the CLDR rules for whole numbers). Most languages have the
singular text for 1 and the plural text for the rest (French: 0 and 1 are singular). Polish has a
third: *one* (1: "1 plik"), *few* (2 to 4, 22 to 24, 32 to 34 and so on, but not 12 to 14:
"2 pliki") and *many* (0, 5 to 21, 25 to 31 ...: "5 plików"). The file has the entry of the
singular English text for *one*, the entry of the plural English text for *many*, and one more
entry for *few*: the plural English text with the prefix `few|` ("few|{} files": "{} pliki").
A test lists every count in the code and fails when `pl.yml` lacks the `few|` entry of one, or
when another language has such an entry. A sentence whose verb must agree with the count is
written so that one wording is right for every form ("Włączono: {}"), or in three forms.
