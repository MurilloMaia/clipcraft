# Translation glossary (Spanish, German, French, Italian, Dutch, Polish, Turkish, Swedish, Ukrainian, Russian, Japanese, Simplified Chinese)

Clipboard-manager words are not invented here. People who use Maccy or Clipy already know
them, so ClipCraft uses the same ones where the meaning matches. Sources, both MIT licensed:

* Maccy, <https://github.com/p0deje/Maccy>: `Maccy/<lang>.lproj/Localizable.strings` and
  `Maccy/Settings/<lang>.lproj/*.strings` for `es`, `de`, `fr` (read 2026-12-06), for `it`
  and `nl` (read 2026-12-13), for `pl`, `tr` and `sv` (read 2026-12-13; the Swedish files
  are mostly empty, so most Swedish words are ClipCraft's own), and for `uk` and `ru` (read
  2026-12-13; some Maccy lines are mistranslated, noted in the table), and for `ja` and
  `zh-Hans` (read 2026-12-15).
* Clipy, <https://github.com/Clipy/Clipy>: `Clipy/Resources/Localizable.xcstrings` and
  `Settings.xcstrings` (it has `de`, `it`, `uk`, `ja` and `zh-Hans`, not `es`, `fr`, `nl` or `ru`).

Only single words and short stock phrases ("Clear history", "Paste automatically") were taken
over; where ClipCraft's own sentence is longer, it is ClipCraft's own. See "Credits" in
`crates/clipcraft-i18n/i18n/README.md`.

ClipCraft's own tone is plain and short: no jokes, no exclamation marks, informal address in
the way Maccy does it (Spanish *tú*, German *du*, French *vous*, Italian *tu*, Dutch *je*), because the buttons and
settings talk to one person. Polish uses *ty* ("Możesz", "Wybierz"), Turkish *sen* ("yapabilirsin",
"Seç"; Maccy's Turkish files say *siz*, ClipCraft does not) Swedish *du* ("du kan", "Välj"), Ukrainian *ти* ("Вибери", "Додай", "Натисни"; not the polite
*ви*, which Maccy and Clipy use) and Russian *ты* ("Выбери", "Добавь", "Нажми"; Maccy's Russian
files say *вы*, ClipCraft does not). A button or an option label may be an infinitive in
Russian ("Удалить", "Показывать"); an instruction is an imperative.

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

| English | Spanish | German | French | Italian | Dutch | Polish | Turkish | Swedish | Ukrainian | Russian | Source |
|---|---|---|---|---|---|---|---|---|---|---|---|
| clipboard | portapapeles | Zwischenablage | presse-papiers | appunti | klembord | schowek | pano | urklipp | буфер обміну | буфер обмена | Maccy es/de/fr, Clipy de; Maccy it/nl, Clipy it; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| history | historial | Verlauf | historique | cronologia | geschiedenis | historia | geçmiş | historik | історія | история | Maccy, Clipy; Clipy it, Maccy nl; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| copy | copiar | kopieren | copier | copiare | kopiëren | kopiuj | kopyala | kopiera | копіювати | копировать | Maccy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| paste | pegar | einfügen | coller | incollare | plakken | wklej | yapıştır | klistra in | вставити | вставить | Maccy; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| paste without formatting | pegar sin formato | ohne Formatierung einfügen | coller sans formatage | incolla senza formattazione | plakken zonder opmaak | wklej bez formatowania | biçimlendirme olmadan yapıştır | klistra in utan formatering | вставити | вставить | Maccy; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| paste automatically | pegar automáticamente | automatisch einfügen | coller automatiquement | incolla automaticamente | automatisch plakken | wklej automatycznie | otomatik yapıştır | klistra in automatiskt | вставити | вставить | Maccy; Maccy, Clipy it; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| pin / pinned | anclar / anclado | anheften / angeheftet | épingler / épinglé | bloccare / bloccato | vastmaken / vastgemaakt | przypnij / przypięty | sabitle / sabitlenmiş (Maccy tr also says "iğnele") | fäst / fäst | закріпити / закріплений | закрепить / закреплённый | Maccy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| unpin | desanclar | lösen (Maccy), "nicht mehr anheften" in a sentence | détacher | sbloccare | losmaken | odepnij | sabitlemeyi kaldır | lossa | відкріпити | открепить | Maccy; Maccy it; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| delete (one item) | eliminar | löschen | supprimer | eliminare | verwijderen | usuń | sil | radera ("ta bort" takes an item out of a list) | видалити | удалить | Maccy; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| clear (the history) | limpiar / borrar el historial | Verlauf löschen | effacer l'historique | cancellare la cronologia | geschiedenis wissen | wyczyść historię | geçmişi temizle | rensa historik | очистити історію | очистить историю | Maccy, Clipy de; Maccy, Clipy it; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| clear all | limpiar todo | alle löschen | tout supprimer | cancella tutto | alles wissen | wyczyść wszystkie | hepsini temizle | rensa allt | очистити все | очистить всё | Maccy; Maccy nl, Clipy it; Maccy pl, tr; Maccy uk; Maccy ru |
| search | buscar / búsqueda | Suche / suchen | recherche / rechercher | ricerca / cercare | zoeken | wyszukiwanie / szukaj | arama / ara | sökning / sök | пошук / шукати | поиск / искать | Maccy; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| preview | vista previa | Vorschau | aperçu | anteprima | voorbeeld | podgląd | önizleme | förhandsvisning | попередній перегляд | предпросмотр | Maccy; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| settings | Configuración (the section), preferencias (in general) | Einstellungen | préférences | Impostazioni | Instellingen | Ustawienia | Ayarlar (Maccy tr: "Tercihler") | Inställningar | Налаштування | Настройки | Maccy es/fr (macOS-style "preferences"), de; Clipy it, macOS names; Maccy pl; macOS names; Maccy uk, Clipy uk; Maccy ru |
| general | general | Allgemein | général | Generali | Algemeen | Ogólne | Genel | Allmänt | Загальні | Основные | Maccy; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| appearance | apariencia | Erscheinungsbild | apparence | Aspetto | Weergave | Wygląd | Görünüm (Maccy tr: "Görünüş") | Utseende | Вигляд (Maccy uk: "Виявлення", a mistranslation) | Внешний вид | Maccy; Maccy pl, tr; Clipy uk; Maccy ru |
| advanced | avanzado | Erweitert | avancé | Avanzate | Geavanceerd | Zaawansowane | Gelişmiş | Avancerat | Розширені | Дополнительно (Maccy ru: "Дополнения") | Maccy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| about | acerca de | Über | à propos | Informazioni | Over | O aplikacji | Hakkında | Om | Про програму (Maccy uk: "Про додаток") | О программе (Maccy ru: "О приложении") | Maccy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| quit | salir | beenden | quitter | chiudere | afsluiten | wyjdź | çık | avsluta | вийти | выйти (Maccy ru: "завершить") | Maccy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| cancel | cancelar | abbrechen | annuler | annullare | annuleren | anuluj | iptal | avbryt | скасувати | отмена | Maccy; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| launch at login | abrir al iniciar sesión | beim Anmelden starten | lancer au démarrage | avviare al login | starten bij inloggen | uruchom przy logowaniu | girişte başlat | starta vid inloggning | запускати під час входу | запускать при входе | Maccy, Clipy de; Maccy, Clipy it; Maccy pl, tr, sv; Maccy uk, Clipy uk; Maccy ru |
| ignore (apps, types) | ignorar | ignorieren (Clipy de: ausschließen) | ignorer | ignorare | negeren | ignoruj | yok say | ignorera | ігнорувати | игнорировать | Maccy, Clipy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| Exclusions (the section; "Exclude apps" until 0.13) | qué ignorar | Ignorieren | à ignorer | da ignorare | negeren | Ignorowane | Hariç tutma | Ignorera | Ігнорування | Игнорирование | the ignore word of Maccy and Clipy; the ignore word of Maccy; ClipCraft; the ignore word of Maccy uk; the ignore word of Maccy ru |
| menu bar | barra de menús | Menüleiste | barre des menus | barra dei menu | menubalk | pasek menu | menü çubuğu | menyrad | рядок меню | строка меню | Maccy; Maccy, Clipy it; Maccy tr; ClipCraft; Clipy uk; ClipCraft |
| menu bar icon | icono de la barra de menús | Menüleistensymbol | icône du menu | icona nella barra dei menu | menubalkpictogram | ikona menu | menü simgesi | menyradsikon | рядок меню | строка меню | Maccy; Clipy it; Maccy pl, tr; ClipCraft; Clipy uk; ClipCraft |
| pop-up | ventana emergente | Popup-Fenster | fenêtre / popup | popup | pop-up | okienko | açılır pencere | popup | спливне вікно | всплывающее окно | Maccy; Maccy pl, tr; ClipCraft; Maccy uk; Maccy ru |
| shortcut | atajo | Tastenkürzel | raccourci | scorciatoia | sneltoets | skrót | kısayol | genväg | скорочення | сочетание клавиш | Clipy de, Maccy; Clipy it, Maccy nl; Maccy tr; ClipCraft; Clipy uk; ClipCraft |
| image(s) / text / files | imagen(es) / texto / archivos | Bild(er) / Text / Dateien | image(s) / texte / fichiers | immagine/i / testo / file | afbeelding(en) / tekst / bestanden | obraz(y) / tekst / pliki | görsel(ler) / metin / dosyalar | bild(er) / text / filer | зображення / текст / файли | изображения / текст / файлы | Maccy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| regular expressions | expresiones regulares | reguläre Ausdrücke | expressions régulières | espressioni regolari | reguliere expressies | wyrażenia regularne | düzenli ifadeler | reguljära uttryck | регулярні вирази | регулярные выражения | Maccy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| exact / fuzzy / mixed (search) | exacta / aproximada / mezclada | exakt / fuzzy / gemischt | exacte / approximative / mixte | esatta / approssimata / mista | exact / vaag / gemengd | dokładne / rozmyte / mieszane | kesin / bulanık / karışık | exakt / ungefärlig / blandad | точний / нечіткий / змішаний | точный / нечёткий / смешанный | Maccy; Maccy pl, tr, sv; Maccy uk; Maccy ru |
| active screen | pantalla activa | aktiver Bildschirm | écran actif | schermo attivo | actief scherm | aktywny ekran | etkin ekran (Maccy tr: "aktif") | aktiv skärm | активний екран | активный экран | Maccy; Maccy pl, tr; ClipCraft; Maccy uk, Clipy uk; Maccy ru |
| size on disk | tamaño | Größe | taille | dimensione | grootte | rozmiar | boyut | storlek | розмір | размер | Maccy; Maccy pl, tr; ClipCraft; Maccy uk; Maccy ru |
| updates / check for updates | actualizaciones / buscar actualizaciones | Updates / nach Updates suchen | mises à jour / vérifier les mises à jour | aggiornamenti / verifica aggiornamenti | updates / controleren op updates | aktualizacje / sprawdź aktualizacje | güncellemeler / güncellemeleri denetle | uppdateringar / sök efter uppdateringar | оновлення / перевірити оновлення | обновления / проверить обновления | Maccy, Clipy; Maccy, Clipy it; Maccy pl, tr, sv; Maccy uk, Clipy uk; ClipCraft |
| universal clipboard | portapapeles universal | universelle Zwischenablage | presse-papiers universel | Appunti universali | universeel klembord | Schowek uniwersalny | Evrensel Pano | Universellt urklipp | універсальний буфер обміну | универсальный буфер обмена | Clipy de; Clipy it; macOS names; Clipy uk; macOS names |
| accessibility | accesibilidad | Bedienungshilfen (macOS) | accessibilité | Accessibilità | Toegankelijkheid | Dostępność | Erişilebilirlik | Hjälpmedel | доступність (macOS: "Універсальний доступ") | универсальный доступ (macOS), специальные возможности (Windows) | macOS names; macOS names; macOS names; macOS names |
| privacy | privacidad | Datenschutz | confidentialité | privacy | privacy | prywatność | gizlilik | sekretess | конфіденційність | конфиденциальность | Maccy; macOS names; Maccy uk; Maccy ru |
| reset | restablecer | zurücksetzen | réinitialiser | reimpostare | terugzetten | zresetuj | sıfırla | nollställ | скинути | сбросить | Maccy; Maccy nl; Maccy pl, tr (sv: "återställ", kept for restore); Maccy uk; Maccy ru |
| restore (from a backup; never the word for reset, #260) | restaurar | wiederherstellen | restaurer | ripristinare | herstellen | przywróć | geri yükle | återställ | відновити | восстановить | ClipCraft; ClipCraft; ClipCraft; ClipCraft |
| AI tools (the Settings section) | herramientas de IA | KI-Werkzeuge | outils d’IA | strumenti IA | AI-tools | narzędzia AI | YZ araçları | AI-verktyg | інструменти ШІ | ИИ-инструменты | ClipCraft; ClipCraft; ClipCraft; ClipCraft |
| rule (a sensitive-text rule) / catalogue / AI only | regla / catálogo / solo IA | Regel / Katalog / nur KI | règle / catalogue / IA seulement | regola / catalogo / solo IA | regel / catalogus / alleen AI | reguła / katalog / tylko AI | kural / katalog / yalnızca YZ | regel / katalog / bara AI | правило / каталог / лише ШІ | правило / каталог / только ИИ | ClipCraft; ClipCraft; ClipCraft; ClipCraft |
| temporary (an item that removes itself) | temporal | temporär | temporaire | temporaneo | tijdelijk | tymczasowy | geçici | tillfällig | тимчасовий | временный | ClipCraft; ClipCraft; ClipCraft; ClipCraft |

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

## Ukrainian and Russian

* Both are written in Cyrillic, drawn by the bundled Inter subset (#265). Ukrainian has ґ є і ї
  and the apostrophe ’ (written ’ everywhere, never the ASCII '); Russian has ё, which is
  written where the word has it ("всё", "ещё"). The two are alike but not the same: do not copy
  a word from one file to the other (Ukrainian "Налаштування" and "відкріпити", Russian
  "Настройки" and "открепить").
* "Snippets" and "Secrets" stay in English and are never declined: one snippet is "snippet", and
  a count is written after a label so that no Cyrillic ending is needed ("Snippets: {}",
  "Secrets: {}", the same text in the three plural forms).
* Ukrainian: pinned is "закріплений", pin "закріпити", unpin "відкріпити"; entries are
  "елементи"; a folder is "тека"; reset is "скинути" and restore (from a backup) "відновити".
  Russian: pinned is "закреплённый", unpin "открепить"; entries are "элементы"; a folder is
  "папка"; reset is "сбросить" and restore (from a backup) "восстановить".
* Texts that talk to the reader avoid the past tense of a verb whose ending shows gender
  ("ти скопіював" / "ты скопировал"): write the thing that was done ("скопійоване",
  "скопированное") or a passive. No text assumes who the reader is.
* The word typed to confirm a reset stays `RESET`, in Latin letters, in both languages (a test
  checks it): a Cyrillic word would need the right keyboard layout.
* Maccy's Ukrainian "Виявлення" for Appearance is a mistranslation; Clipy's "Вигляд" is used.
* Searching: `fold` lowers Cyrillic case ("РУССКИЙ" finds "русский") and does not merge letters
  that only look alike (й is not и, ё is not е, ї is not і), so a Russian search typed with е
  does not find ё. That is the same for the history search, whose index is built with `fold`.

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

Ukrainian and Russian have the same three forms with other boundaries (`OneFewManyEast`):
*one* is every count ending in 1 except 11 ("1 елемент", "21 елемент", "101 элемент"), *few* is
2 to 4, 22 to 24 and so on except 12 to 14 ("2 елементи", "24 элемента"), and *many* is 0, 5 to
20, 25 to 30 ... ("5 елементів", "11 элементов"). The entry of the English singular text is the
one form, the entry of the plural text the many form and the `few|` entry the few form, as in
Polish; the tests list the counts for all three languages. A sentence whose verb must agree is
written in three forms, or with a label before the number ("Видалено елементів: {}").

## Japanese and Simplified Chinese

Both are drawn with the system's own fonts: ClipCraft ships none for these scripts, and eframe
finds a system font for any character the bundled fonts lack (#266). The fonts are picked for
the language chosen in ClipCraft, so a Japanese window draws Han characters in their Japanese
forms and a Chinese window in their Chinese forms.

* Japanese (`ja`): sentences in the polite です/ます form; buttons, menu items, labels and
  options are short nouns or verb stems ("削除", "ペースト", "ピン留め"), as macOS and Maccy write
  them. Full-width punctuation: 、。「」（）：！？, no space before or after it; no space
  between Japanese and Latin words or numbers ("Snippetを追加", "10件"), except after a key
  symbol ("⌘ キー"). The ellipsis of a button that opens more is
  "…" (U+2026), as in English.
* Simplified Chinese (`zh-Hans`): plain, neutral sentences addressing the reader as 你 (never
  您), as Maccy and Clipy do. Full-width punctuation: ，。：；！？（）“”, with a space between
  Chinese and a Latin word or a number ("打开 App", "共 3 项"), as Apple's Chinese does. The
  ellipsis is "…" (U+2026).
* Neither language has plural forms: the singular and plural English texts of a count get the
  same translation ("{} 件" / "{} 项"; Japanese writes no space: "{}件").
* "Snippets" and "Secrets" stay in English, as everywhere; Japanese says "Snippet" / "Secret"
  with no katakana and no plural ending ("Snippet を追加" is wrong: "Snippetを追加"), Chinese
  "Snippet" / "Secret" with spaces around them ("新建 Snippet").
* The word typed to confirm a reset stays `RESET`, in Latin letters (a test checks it).
* Dates are written year first, with the month as a number ("2026年12月15日"):
  `Language::year_first` orders the parts and `"date|{} {} {}"` is "{}年{}{}日" in both.
* Searching: the history index works on any three characters in a row (trigram), so a
  Japanese or Chinese word of three or more characters is found anywhere in a text; a shorter
  search reads through the texts instead.

| English | Japanese | Simplified Chinese | Source |
|---|---|---|---|
| clipboard | クリップボード | 剪贴板 | Maccy ja, zh-Hans |
| history | 履歴 | 历史记录 | Maccy, Clipy |
| copy | コピー | 复制 | macOS; Clipy zh-Hans |
| paste | ペースト | 粘贴 | Maccy, Clipy |
| paste as plain text (without formatting) | プレーンテキストとしてペースト | 粘贴为纯文本 | Clipy |
| paste automatically | 自動でペースト | 自动粘贴 | Clipy |
| pin / pinned | ピン留め / ピン留め済み | 固定 / 已固定 | Maccy |
| unpin | ピン留めを外す | 取消固定 | Maccy |
| delete (one item) | 削除 | 删除 | Maccy, Clipy |
| remove (from a list) | 削除 | 移除 | Clipy |
| clear (the history) | 履歴をクリア | 清除历史记录 | Maccy, Clipy |
| clear all | すべてクリア (Maccy: 全てクリア; ClipCraft writes すべて everywhere) | 全部清除 | Maccy |
| search | 検索 | 搜索 | Maccy |
| preview | プレビュー | 预览 | Clipy |
| settings | 設定 | 设置 | Clipy (Maccy zh-Hans: "偏好设置") |
| general | 一般 | 通用 | Clipy |
| appearance | 外観 | 外观 | macOS names |
| advanced | 詳細 | 高级 | macOS names |
| about | ClipCraftについて | 关于 ClipCraft | Maccy |
| quit | 終了 | 退出 | Maccy, Clipy |
| cancel | キャンセル | 取消 | Maccy, Clipy |
| launch at login | ログイン時に起動 | 登录时启动 | Clipy |
| ignore (apps, types) / Exclusions | 除外 / 除外 | 排除 / 排除 | Clipy |
| menu bar / menu bar icon | メニューバー / メニューバーアイコン | 菜单栏 / 菜单栏图标 | Clipy |
| pop-up | ポップアップ | 弹出窗口 | ClipCraft |
| shortcut | ショートカット | 快捷键 | Clipy |
| image(s) / text / files | 画像 / テキスト / ファイル | 图像 / 文本 / 文件 | Maccy, Clipy |
| item (of the history) | 項目 | 项目 (after a number: 项) | Maccy, Clipy |
| paused | 一時停止中 | 已暂停 | Maccy |
| updates / check for updates | アップデート / アップデートを確認 | 更新 / 检查更新 | Clipy |
| accessibility | アクセシビリティ | 辅助功能 | Clipy ja; macOS names |
| privacy | プライバシー | 隐私 | macOS names |
| reset | リセット | 重置 | macOS names |
| restore (from a backup) | 復元 | 恢复 | macOS names |
| temporary | 一時的 | 临时 | ClipCraft |
| app / window / folder | アプリ / ウインドウ / フォルダ | App / 窗口 / 文件夹 | macOS names |
| vault (the system's) / keychain | 保管庫 / キーチェーン | 保险库 / 钥匙串 | macOS names; ClipCraft |
| import / export | 読み込む / 書き出す | 导入 / 导出 | macOS names |
| click | クリック | 点按 | macOS names |
| tour | ツアー | 导览 | ClipCraft |
| AI tools | AIツール | AI 工具 | ClipCraft |
