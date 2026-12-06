//! Portuguese (Brazil) translations: (English, Português).
//! Anything missing here simply shows in English.
//!
//! Words for Portuguese:
//! * "Secrets" and "Snippets" stay in English (#23, the owner's decision of 2026-11-25). They
//!   are masculine: "o secret" / "os secrets", "o snippet" / "os snippets". Lower case for the
//!   things ("Nenhum secret ainda", "Adicionar aos snippets"), capitalized only for the screen
//!   of that name, without an article ("Salvar em Secrets", "na tela Snippets").
//! * The exclude-apps feature is "Ignorar apps" / "apps ignorados", never "excluir", which
//!   reads as "delete" (#22).
//! * Pausing is "Salvando cópias" / "Pausado" and "o salvamento", never "gravar" (#20).
//! * An entry "context|text" is for `tc(context, text)`: the same English word shown in two
//!   places that need different Portuguese.

pub const PT: &[(&str, &str)] = &[
    // Tabs, sections, common words
    ("History", "Histórico"),
    ("Settings", "Configurações"),
    ("General", "Geral"),
    ("Appearance", "Aparência"),
    ("Pop-up", "Pop-up"),
    ("Menu bar", "Barra de menus"),
    ("Tray menu", "Menu da bandeja"),
    ("Types", "Tipos"),
    ("Exclude apps", "Ignorar apps"),
    ("Shortcuts", "Atalhos"),
    ("Privacy & secrets", "Privacidade e secrets"),
    ("Advanced", "Avançado"),
    ("About", "Sobre"),
    ("All", "Tudo"),
    ("Text", "Texto"),
    ("Images", "Imagens"),
    ("Pinned", "Fixados"),
    ("Temporary", "Temporários"),
    ("Hidden", "Oculto"),
    // Badges on one item, beside the "Pinned" (plural) filter
    ("item|Pinned", "Fixado"),
    ("item|Temporary", "Temporário"),
    ("item|Hidden", "Oculto"),
    ("Picture", "Imagem"),
    ("Name", "Nome"),
    ("Title", "Título"),
    ("Size", "Tamanho"),
    // The date a secret was saved. "Saved" alone is the name of the snippet folder (below).
    ("Saved on", "Salvo em"),
    ("Used", "Usado"),
    ("{} times", "{} vezes"),
    ("{} × {} pixels", "{} × {} pixels"),
    // The name of a picture nobody renamed
    ("Picture {} × {}", "Imagem {} × {}"),
    // After a masked password: "•••••••• (13 characters)"
    ("({} character)", "({} caractere)"),
    ("({} characters)", "({} caracteres)"),
    ("Copy", "Copiar"),
    ("Paste", "Colar"),
    ("Pin", "Fixar"),
    ("Unpin", "Desafixar"),
    ("Delete", "Apagar"),
    ("Show", "Mostrar"),
    ("Hide", "Ocultar"),
    ("Save", "Salvar"),
    ("Cancel", "Cancelar"),
    ("Add", "Adicionar"),
    ("Add {}", "Adicionar {}"),
    ("Remove", "Remover"),
    ("Skip", "Pular"),
    ("Export…", "Exportar…"),
    ("Import…", "Importar…"),
    ("Browse…", "Procurar…"),
    ("Search", "Busca"),
    ("on", "ligado"),
    ("off", "desligado"),
    ("Off", "Desligado"),
    ("Empty", "Vazio"),
    ("Imported", "Importado"),
    ("NEW", "NOVO"),
    // Sidebar and status bar
    ("Saving copies", "Salvando cópias"),
    ("Paused", "Pausado"),
    // Names said by a screen reader (#41).
    ("Save new copies", "Salvar novas cópias"),
    ("Hidden item", "Item oculto"),
    // The space bar, in a shortcut (#49).
    ("Space", "Espaço"),
    // The button next to a shortcut box that opens the by-hand builder (#50).
    (
        "Click to stop saving new copies",
        "Clique para parar de salvar novas cópias",
    ),
    (
        "Click to save new copies again",
        "Clique para voltar a salvar novas cópias",
    ),
    ("Light", "Claro"),
    ("Dark", "Escuro"),
    ("Open from any app", "Abra de qualquer app"),
    ("items", "itens"),
    ("pinned", "fixados"),
    // History
    ("Clear history…", "Limpar histórico…"),
    ("Clear history", "Limpar histórico"),
    ("Clear search", "Limpar busca"),
    ("Removes itself in {}", "Some sozinho em {}"),
    (
        "Copy, step aside and paste into the app you were using",
        "Copia, sai da frente e cola no app que você estava usando",
    ),
    ("Save to Secrets…", "Salvar em Secrets…"),
    (
        "Keep it in your system's secure vault under a name",
        "Guardar no cofre seguro do sistema com um nome",
    ),
    ("Keep it (not temporary)", "Manter (não temporário)"),
    (
        "Temporary items delete themselves after the time set in Settings",
        "Itens temporários se apagam depois do tempo definido nas Configurações",
    ),
    ("Copied", "Copiado"),
    (
        "Copied to clipboard",
        "Copiado para a área de transferência",
    ),
    ("Pasted", "Colado"),
    (
        "History cleared (pinned items kept)",
        "Histórico limpo (fixados mantidos)",
    ),
    (
        "Couldn't reach the clipboard",
        "Não foi possível acessar a área de transferência",
    ),
    (
        "Copied. To paste for you, allow “{}” under Accessibility",
        "Copiado. Para colar por você, permita “{}” em Acessibilidade",
    ),
    (
        "Allowed to paste into other apps",
        "Pode colar em outros apps",
    ),
    (
        "Not allowed to paste yet: switch on “ClipCraft” under Privacy & Security → Accessibility.",
        "Ainda sem permissão para colar: ative “ClipCraft” em Privacidade e Segurança → Acessibilidade.",
    ),
    (
        "Not allowed to paste yet: ClipCraft was started by “{}”, so macOS wants “{}” switched on under Privacy & Security → Accessibility.",
        "Ainda sem permissão para colar: o ClipCraft foi aberto pelo “{}”, então o macOS quer “{}” ativado em Privacidade e Segurança → Acessibilidade.",
    ),
    ("Ask for permission", "Pedir permissão"),
    (
        "Open Accessibility settings",
        "Abrir ajustes de Acessibilidade",
    ),
    (
        "Couldn't open System Settings. Open it yourself and go to Privacy & Security → Accessibility.",
        "Não foi possível abrir os Ajustes do Sistema. Abra você mesmo e vá em Privacidade e Segurança → Acessibilidade.",
    ),
    (
        "Couldn't open the release page in your browser.",
        "Não foi possível abrir a página da versão no navegador.",
    ),
    (
        "Couldn't open the data folder.",
        "Não foi possível abrir a pasta de dados.",
    ),
    (
        "After switching it on, quit ClipCraft and open it again.",
        "Depois de ativar, feche o ClipCraft e abra de novo.",
    ),
    (
        "If it's already on, remove ClipCraft from the list with −, then press Ask for permission again.",
        "Se já estiver ativado, remova o ClipCraft da lista com −, depois clique em Pedir permissão de novo.",
    ),
    (
        "Global shortcuts are unavailable here: {}",
        "Atalhos globais não estão disponíveis aqui: {}",
    ),
    (
        "The tray icon couldn't be created: {}",
        "Não foi possível criar o ícone da bandeja: {}",
    ),
    ("Clear history?", "Limpar o histórico?"),
    (
        "This removes what you copied. Pinned items can stay.",
        "Isso apaga o que você copiou. Os fixados podem ficar.",
    ),
    (
        "Keep pinned, clear the rest",
        "Manter fixados, limpar o resto",
    ),
    ("Clear everything", "Limpar tudo"),
    // Deleting safely: undo, confirmations, shown values masked again
    ("Deleted", "Apagado"),
    ("Undo", "Desfazer"),
    ("Restored", "Restaurado"),
    ("This can't be undone.", "Não dá para desfazer."),
    ("Hidden again in {} s", "Oculto de novo em {} s"),
    // Kinds
    ("Card number", "Número de cartão"),
    ("Password", "Senha"),
    ("Secret key", "Chave secreta"),
    // Snippets
    ("Delete folder", "Apagar pasta"),
    ("New folder", "Nova pasta"),
    ("Delete snippet", "Apagar snippet"),
    ("New snippet", "Novo snippet"),
    ("Folder name", "Nome da pasta"),
    (
        "Today's date when the snippet is pasted, like 2026-11-25",
        "A data do dia em que o snippet é colado, como 2026-11-25",
    ),
    (
        "The time when the snippet is pasted, like 14:05",
        "A hora em que o snippet é colado, como 14:05",
    ),
    (
        "What is on the clipboard when the snippet is pasted",
        "O que estiver na área de transferência quando o snippet for colado",
    ),
    (
        "ClipCraft .json or Clipy's exported .xml",
        ".json do ClipCraft ou .xml exportado do Clipy",
    ),
    ("Snippets exported", "Snippets exportados"),
    ("Replies", "Respostas"),
    ("Thanks", "Obrigado"),
    (
        "Thanks for getting in touch! I'll get back to you soon.",
        "Obrigado pelo contato! Respondo em breve.",
    ),
    ("Signature", "Assinatura"),
    ("Best regards,\nYour Name", "Atenciosamente,\nSeu Nome"),
    ("Stamps", "Carimbos"),
    ("Today's date", "Data de hoje"),
    ("Date and time", "Data e hora"),
    // Secrets
    ("Find by name", "Buscar pelo nome"),
    ("Save to Secrets", "Salvar em Secrets"),
    (
        "Kept in {} under a name you choose. It stays until you delete it.",
        "Guardado no {} com o nome que você escolher. Fica até você apagar.",
    ),
    (
        "e.g. Bank card, Wi-Fi at home, GitHub token",
        "ex.: Cartão do banco, Wi-Fi de casa, token do GitHub",
    ),
    (
        "Couldn't save the secret in the system vault.",
        "Não deu para guardar o secret no cofre do sistema.",
    ),
    ("Saved “{}” to Secrets", "“{}” salvo em Secrets"),
    (
        "Keep passwords, card numbers and keys safe with a name.",
        "Guarde senhas, cartões e chaves com segurança, com um nome.",
    ),
    ("Unpin from history", "Desafixar do histórico"),
    ("Pin in history", "Fixar no histórico"),
    (
        "Pinned secrets stay at the top of the history and the menu, by name only",
        "Os secrets fixados ficam no topo do histórico e do menu, só com o nome",
    ),
    ("Secret deleted", "Secret apagado"),
    ("Stored in", "Guardado em"),
    (
        "When you copy a secret it never enters the history, and it is wiped from the clipboard after {} (set in Settings).",
        "Ao copiar um secret, ele nunca entra no histórico e é apagado da área de transferência depois de {} (definido nas Configurações).",
    ),
    (
        "When you copy a secret it never enters the history.",
        "Ao copiar um secret, ele nunca entra no histórico.",
    ),
    ("Open in Secrets", "Abrir em Secrets"),
    ("Remove from history", "Tirar do histórico"),
    ("Untitled secret", "Secret sem nome"),
    ("your macOS Keychain", "Keychain do macOS"),
    (
        "Windows Credential Manager",
        "Gerenciador de Credenciais do Windows",
    ),
    (
        "your system keyring (Secret Service)",
        "chaveiro do sistema (Secret Service)",
    ),
    (
        "memory only (sample data)",
        "cofre de exemplo (só na memória)",
    ),
    // Settings: General
    ("Shortcut opens", "O atalho abre"),
    ("Behavior", "Comportamento"),
    (
        "Start ClipCraft when I log in",
        "Abrir o ClipCraft ao fazer login",
    ),
    ("Couldn't change it: {}", "Não foi possível mudar: {}"),
    (
        "Paste automatically after choosing an item",
        "Colar automaticamente ao escolher um item",
    ),
    (
        "Hide the window after choosing",
        "Ocultar a janela ao escolher",
    ),
    ("History limit", "Limite do histórico"),
    ("Sort history by", "Ordenar histórico por"),
    ("Last used", "Último uso"),
    ("Time copied", "Hora da cópia"),
    ("Most used", "Mais usados"),
    ("Automatic deletion", "Apagar automaticamente"),
    (
        "Clear history when ClipCraft quits",
        "Limpar o histórico ao sair do ClipCraft",
    ),
    (
        "Clear history periodically",
        "Limpar o histórico periodicamente",
    ),
    ("Every hour", "A cada hora"),
    ("Every day", "Todo dia"),
    ("Every week", "Toda semana"),
    ("Remove items older than", "Remover itens com mais de"),
    (" days", " dias"),
    (
        "Lower the history limit?",
        "Diminuir o limite do histórico?",
    ),
    (
        "This removes the oldest item. Lower the limit?",
        "Isso remove o item mais antigo. Diminuir o limite?",
    ),
    (
        "This removes the {} oldest items. Lower the limit?",
        "Isso remove os {} itens mais antigos. Diminuir o limite?",
    ),
    ("Lower the limit", "Diminuir o limite"),
    ("Remove old items?", "Remover itens antigos?"),
    // {} is "1 day" or "7 days"
    (
        "This removes 1 item older than {}. Continue?",
        "Isso remove 1 item com mais de {}. Continuar?",
    ),
    (
        "This removes {} items older than {}. Continue?",
        "Isso remove {} itens com mais de {}. Continuar?",
    ),
    ("{} day", "{} dia"),
    ("{} days", "{} dias"),
    ("Remove them", "Remover"),
    (
        "Pinned items, snippets and secrets are never removed.",
        "Fixados, snippets e secrets nunca são removidos.",
    ),
    ("Window", "Janela"),
    (
        "Hide the Dock icon while hidden",
        "Esconder o ícone do Dock enquanto escondido",
    ),
    // Settings: Appearance
    ("Language", "Idioma"),
    ("Match system", "Igual ao sistema"),
    ("This computer is set to {}.", "Este computador está em {}."),
    ("Theme", "Tema"),
    ("Accent color", "Cor de destaque"),
    ("Glow", "Brilho"),
    ("Soft", "Suave"),
    ("Normal", "Normal"),
    ("Strong", "Forte"),
    (
        "The light around focused and selected things.",
        "A luz em volta do que está focado e selecionado.",
    ),
    ("Glass panels", "Painéis de vidro"),
    (
        "How much the background shows through the side panels.",
        "Quanto o fundo aparece através dos painéis laterais.",
    ),
    ("Background", "Fundo"),
    ("Moving grid", "Grade em movimento"),
    ("Still grid", "Grade parada"),
    ("Plain", "Liso"),
    ("Density", "Densidade"),
    ("Compact", "Compacta"),
    ("Comfortable", "Confortável"),
    ("Spacious", "Espaçosa"),
    (
        "How tall the rows in lists are.",
        "A altura das linhas nas listas.",
    ),
    ("Interface size", "Tamanho da interface"),
    ("Small", "Pequeno"),
    ("Large", "Grande"),
    ("Larger", "Maior"),
    (
        "Makes text and controls bigger or smaller everywhere.",
        "Deixa textos e controles maiores ou menores em todo lugar.",
    ),
    ("Icons", "Ícones"),
    ("Line icons", "Ícones de linha"),
    ("Emoji", "Emoji"),
    (
        "Show copied text in a monospace font in previews",
        "Mostrar o texto copiado em fonte monoespaçada nas prévias",
    ),
    // Links (#222)
    ("Open in browser", "Abrir no navegador"),
    ("Copy without tracking", "Copiar sem rastreamento"),
    ("Copy as Markdown link", "Copiar como link Markdown"),
    (
        "Open this link in your browser",
        "Abre este link no seu navegador",
    ),
    (
        "Copy the link without utm_ and click-id parameters",
        "Copia o link sem os parâmetros utm_ e de identificação de clique",
    ),
    ("Open link in browser", "Abrir o link no navegador"),
    (
        "Copy link without tracking",
        "Copiar o link sem rastreamento",
    ),
    ("Copy link as Markdown", "Copiar o link como Markdown"),
    (
        "Practice: nothing was opened or copied",
        "Prática: nada foi aberto nem copiado",
    ),
    ("Couldn't open the link", "Não foi possível abrir o link"),
    (
        "Nothing to remove: copied as it is",
        "Nada a remover: copiado como está",
    ),
    ("Copied without tracking", "Copiado sem rastreamento"),
    ("Copied as a Markdown link", "Copiado como link Markdown"),
    // Marks for the blanks at the ends of a text, and the sign of a copy (#232)
    (
        "Show spaces and line breaks at the ends",
        "Mostrar espaços e quebras de linha nas pontas",
    ),
    ("Ends with", "Termina com"),
    ("A line break", "Uma quebra de linha"),
    ("When a copy is saved", "Quando uma cópia é salva"),
    (
        "Blink the icon when a copy is saved",
        "Piscar o ícone quando uma cópia é salva",
    ),
    (
        "Play a sound when a copy is saved",
        "Tocar um som quando uma cópia é salva",
    ),
    (
        "Both are off by default. A copy that is left out (an excluded app, a pattern, saving paused) dims the icon instead and plays no sound. Nothing appears on screen. With Reduce motion the blink is one short, steady change.",
        "Os dois vêm desligados. Uma cópia que fica de fora (um app ignorado, um padrão, o salvamento pausado) escurece o ícone em vez disso e não toca som. Nada aparece na tela. Com Reduzir movimento, o piscar vira uma única mudança breve e estável.",
    ),
    (
        "Reduce motion (no moving background, pulses or slides)",
        "Reduzir movimento (sem fundo animado, pulsos ou deslizes)",
    ),
    ("Coral", "Coral"),
    ("Cyan", "Ciano"),
    ("Blue", "Azul"),
    ("Violet", "Violeta"),
    ("Emerald", "Esmeralda"),
    ("Amber", "Âmbar"),
    ("Rose", "Rosa"),
    (
        "Meeting notes: launch review on Thursday",
        "Anotações: revisão do lançamento na quinta",
    ),
    // Settings: Pop-up
    ("The quick pop-up", "O pop-up rápido"),
    (
        "The full ClipCraft window",
        "A janela completa do ClipCraft",
    ),
    ("At the pointer", "No ponteiro"),
    (
        "Under the menu-bar icon",
        "Embaixo do ícone da barra de menus",
    ),
    ("In the middle of the screen", "No meio da tela"),
    ("Where it was last time", "Onde estava da última vez"),
    (
        "The middle of the screen means the screen the pointer is on.",
        "O meio da tela é o da tela onde está o ponteiro.",
    ),
    ("Exact", "Exata"),
    ("Fuzzy", "Aproximada"),
    (
        "Finds the letters in order with gaps: “mtng nts” finds “meeting notes”.",
        "Encontra as letras em ordem, com espaços: “anot reun” acha “anotações da reunião”.",
    ),
    (
        "Finds a pattern, like \\d{4} for four digits in a row.",
        "Encontra um padrão, como \\d{4} para quatro dígitos seguidos.",
    ),
    ("Highlight matches", "Destacar o que foi encontrado"),
    ("Color", "Cor"),
    ("Underline", "Sublinhado"),
    (
        "Preview panel with details (⌃Space toggles it)",
        "Painel de prévia com detalhes (⌃Espaço liga e desliga)",
    ),
    (
        "Search field (when off, just start typing)",
        "Campo de busca (desligado, é só começar a digitar)",
    ),
    (
        "The icon of the app each item came from",
        "O ícone do app de onde cada item veio",
    ),
    (
        "A color swatch for color codes like #4078FF",
        "Uma amostra de cor para códigos como #4078FF",
    ),
    (
        "Footer with Clear history and Settings",
        "Rodapé com Limpar histórico e Configurações",
    ),
    ("Keys in the pop-up", "Teclas no pop-up"),
    ("Settings…", "Configurações…"),
    (
        "Open the full ClipCraft window",
        "Abrir a janela completa do ClipCraft",
    ),
    ("Preview (⌃Space)", "Prévia (⌃Espaço)"),
    ("Preview", "Prévia"),
    ("Preview (Ctrl+Space)", "Prévia (Ctrl+Espaço)"),
    ("Open ClipCraft", "Abrir o ClipCraft"),
    ("Dimensions", "Dimensões"),
    ("{} character", "{} caractere"),
    ("{} characters", "{} caracteres"),
    ("{} word", "{} palavra"),
    ("{} words", "{} palavras"),
    ("{} line", "{} linha"),
    ("{} lines", "{} linhas"),
    // Settings: Menu bar
    ("Icon", "Ícone"),
    (
        "Show the icon with a quick menu",
        "Mostrar o ícone com um menu rápido",
    ),
    ("Style", "Estilo"),
    ("Clipboard", "Prancheta"),
    ("Stack", "Pilha"),
    ("Bookmark", "Marcador"),
    ("Items shown at the top level", "Itens no primeiro nível"),
    (
        "The rest is grouped into folders. Set to 0 to group everything into folders.",
        "O resto fica agrupado em pastas. Use 0 para agrupar tudo em pastas.",
    ),
    ("Items per folder", "Itens por pasta"),
    ("Maximum text length", "Tamanho máximo do texto"),
    ("Copying the same thing", "Copiar a mesma coisa"),
    (
        "Save it again when it is copied again",
        "Salvar de novo quando copiar de novo",
    ),
    (
        "Replace the previous entry (move it to the top)",
        "Substituir a anterior (levar para o topo)",
    ),
    ("Menu items", "Itens do menu"),
    ("Number the items", "Numerar os itens"),
    ("Start numbering at 0", "Começar a numeração no 0"),
    ("Show snippet folders", "Mostrar pastas de snippets"),
    (
        "Show snippets above the history",
        "Mostrar snippets acima do histórico",
    ),
    (
        "Add a menu item to clear the history",
        "Adicionar um item para limpar o histórico",
    ),
    (
        "Ask before clearing the history",
        "Perguntar antes de limpar o histórico",
    ),
    ("Previews", "Prévias"),
    ("Show pictures", "Mostrar imagens"),
    (
        "macOS shows menu pictures at most 18 points tall.",
        "O macOS mostra imagens no menu com no máximo 18 pontos de altura.",
    ),
    (
        "Show a color swatch for color codes like #4078FF",
        "Mostrar uma amostra de cor para códigos como #4078FF",
    ),
    // Settings: Types
    ("Save to history", "Salvar no histórico"),
    (
        "Text (also links, rich text and HTML, kept as plain text)",
        "Texto (inclui links, texto formatado e HTML, guardados como texto simples)",
    ),
    ("Pictures and screenshots", "Imagens e capturas de tela"),
    ("Marked confidential", "Marcado como confidencial"),
    (
        "Password managers and some other apps mark what they copy as confidential.",
        "Gerenciadores de senha e alguns apps marcam o que copiam como confidencial.",
    ),
    ("Keep it as temporary", "Guardar como temporário"),
    ("Don't save it", "Não salvar"),
    ("Save it like anything else", "Salvar como qualquer outro"),
    (
        "Only macOS tells apps about this mark.",
        "Só o macOS informa essa marca aos apps.",
    ),
    (
        "Don't save what was copied on my other Apple devices",
        "Não salvar o que foi copiado nos meus outros aparelhos Apple",
    ),
    (
        "Copies that apps mark as short-lived (like auto-generated one-time codes) are never saved.",
        "Cópias que os apps marcam como passageiras (como códigos de uso único) nunca são salvas.",
    ),
    // Settings: Exclude
    ("Ignore the apps listed", "Ignorar os apps da lista"),
    (
        "Ignore all apps except the ones listed",
        "Ignorar todos os apps menos os da lista",
    ),
    (
        "Only what you copy in the listed apps is saved.",
        "Só o que você copia nos apps da lista é salvo.",
    ),
    (
        "Nothing you copy while one of these apps is in front is saved.",
        "Nada que você copia com um destes apps na frente é salvo.",
    ),
    (
        "On Wayland, apps can't see which app is in front, so ClipCraft can't exclude apps or tell where a copy came from. To use this list, sign in with an X11 (Xorg) session.",
        "No Wayland, os apps não conseguem ver qual app está na frente, então o ClipCraft não consegue ignorar apps nem saber de onde veio uma cópia. Para usar esta lista, entre com uma sessão X11 (Xorg).",
    ),
    (
        "This desktop doesn't say which app is in front, so ClipCraft can't exclude apps or tell where a copy came from.",
        "Esta área de trabalho não informa qual app está na frente, então o ClipCraft não consegue ignorar apps nem saber de onde veio uma cópia.",
    ),
    ("No apps excluded.", "Nenhum app ignorado."),
    ("Choose apps to exclude", "Escolher apps para ignorar"),
    ("Remove the selected app", "Remover o app selecionado"),
    ("Recent apps ▾", "Apps recentes ▾"),
    ("Apps you used recently", "Apps usados recentemente"),
    (
        "Switch to the app once, then come back here.",
        "Abra o app uma vez e volte aqui.",
    ),
    ("not a valid pattern", "padrão inválido"),
    ("a pattern, like ^\\d{6}$", "um padrão, como ^\\d{6}$"),
    (
        "Nothing copied while these apps are in front is saved.",
        "Nada copiado com estes apps na frente é salvo.",
    ),
    ("Search applications", "Buscar aplicativos"),
    ("Looking for applications…", "Procurando aplicativos…"),
    (
        "No apps match. Use Browse… to pick one from anywhere.",
        "Nenhum app encontrado. Use Procurar… para escolher um de qualquer pasta.",
    ),
    (
        "Pick an app from any folder",
        "Escolher um app de qualquer pasta",
    ),
    ("Applications", "Aplicativos"),
    // Settings: Shortcuts
    ("Open history", "Abrir histórico"),
    ("Open settings", "Abrir configurações"),
    (
        "Press the keys…  (Esc cancels)",
        "Aperte as teclas…  (Esc cancela)",
    ),
    ("Click to record", "Clique para definir"),
    ("Remove this shortcut", "Remover este atalho"),
    (
        "These work from any app. Click a box and press the keys you want.",
        "Funcionam em qualquer app. Clique numa caixa e aperte as teclas que quiser.",
    ),
    (
        "Every shortcut inside ClipCraft. The shortcuts above work from any app; these work while ClipCraft is in front.",
        "Todos os atalhos dentro do ClipCraft. Os atalhos acima funcionam em qualquer app; estes, com o ClipCraft em primeiro plano.",
    ),
    ("Everywhere in the window", "Em toda a janela"),
    ("Quick pop-up", "Pop-up rápido"),
    // Settings: Privacy
    (
        "New in ClipCraft: classic clipboard managers keep everything you copy. Here passwords, card numbers and keys can delete themselves, and anything can be kept as a named secret in your system's vault.",
        "Novo no ClipCraft: gerenciadores clássicos guardam tudo o que você copia. Aqui senhas, cartões e chaves podem se apagar sozinhos, e qualquer coisa pode virar um secret com nome no cofre do sistema.",
    ),
    ("Temporary items", "Itens temporários"),
    ("Delete themselves after", "Se apagam depois de"),
    (
        "Also wipe them from the clipboard (and secrets you copy)",
        "Também apagar da área de transferência (e os secrets copiados)",
    ),
    (
        "Temporary items are never written to disk.",
        "Itens temporários nunca são gravados no disco.",
    ),
    ("Passwords, cards, keys", "Senhas, cartões, chaves"),
    ("Spot them automatically", "Detectar automaticamente"),
    ("Make them temporary", "Torná-los temporários"),
    ("Don't record them at all", "Não salvar de jeito nenhum"),
    ("Keep them, just hidden", "Manter, só que ocultos"),
    (
        "Hide their contents until I press Show",
        "Ocultar o conteúdo até eu apertar Mostrar",
    ),
    ("1 secret saved in {}", "1 secret guardado · {}"),
    ("{} secrets saved in {}", "{} secrets guardados · {}"),
    (
        "Use “Save to Secrets” on any item to keep it under a name. In the history and the menu it shows as 🔒 and its name only.",
        "Use “Salvar em Secrets” em qualquer item para guardá-lo com um nome. No histórico e no menu ele aparece com 🔒 e só o nome.",
    ),
    ("Manage secrets…", "Gerenciar secrets…"),
    ("Your data", "Seus dados"),
    ("Export history…", "Exportar histórico…"),
    ("How it works", "Como funciona"),
    (
        "1. Spotting sensitive text (each time you copy)",
        "1. Detectar texto sensível (a cada cópia)",
    ),
    (
        "Card number: only digits, spaces or dashes, 13–19 digits, and it passes the Luhn check-digit rule that real cards follow.",
        "Cartão: só dígitos, espaços ou traços, de 13 a 19 dígitos, e passa no dígito verificador (Luhn) que todo cartão real segue.",
    ),
    (
        "Secret key: a private-key block, a 16+ character word starting with a known key prefix (sk-, ghp_, github_pat_, glpat-, xoxb-, AIza, AKIA…), or a login token (eyJ… with three dot-separated parts).",
        "Chave secreta: um bloco de chave privada, uma palavra de 16+ caracteres começando com um prefixo conhecido (sk-, ghp_, github_pat_, glpat-, xoxb-, AIza, AKIA…) ou um token de login (eyJ… com três partes separadas por ponto).",
    ),
    (
        "Password-like: one word of 8–64 characters mixing at least 3 of lowercase, UPPERCASE, digits and symbols — but not a link, path, e-mail or code.",
        "Parecido com senha: uma palavra de 8 a 64 caracteres misturando pelo menos 3 entre minúsculas, MAIÚSCULAS, dígitos e símbolos — mas não um link, caminho, e-mail ou código.",
    ),
    (
        "macOS: password managers mark what they copy as confidential; Types decides what happens to it. Short-lived copies (one-time codes) are never saved.",
        "macOS: gerenciadores de senha marcam o que copiam como confidencial; Tipos decide o que acontece. Cópias passageiras (códigos de uso único) nunca são salvas.",
    ),
    (
        "Text longer than 4096 characters is never checked. You can fix a wrong guess with “Make temporary” or “Keep it”.",
        "Textos com mais de 4096 caracteres não são verificados. Dá para corrigir um palpite errado com “Tornar temporário” ou “Manter”.",
    ),
    ("2. Temporary items", "2. Itens temporários"),
    (
        "They get a removal time = copy time + the time set below; a ring counts down and turns red in the last 10 seconds.",
        "Recebem uma hora para sumir = hora da cópia + o tempo definido abaixo; um anel faz a contagem e fica vermelho nos últimos 10 segundos.",
    ),
    (
        "Every half second the clipboard watcher removes expired items — even while the window is hidden — and wipes the clipboard if it still holds that text.",
        "A cada meio segundo o observador remove os itens vencidos — mesmo com a janela escondida — e limpa a área de transferência se ela ainda tiver aquele texto.",
    ),
    (
        "They are never written to disk and stay hidden until you press Show; search only matches their type.",
        "Nunca vão para o disco e ficam ocultos até você apertar Mostrar; a busca só encontra o tipo deles.",
    ),
    ("3. Secrets", "3. Secrets"),
    (
        "In the history and the menu a secret shows as 🔒 name ••••••. Copying one never adds it to the history, and the clipboard is wiped after the time set below.",
        "No histórico e no menu um secret aparece como 🔒 nome ••••••. Copiar um nunca o coloca no histórico, e a área de transferência é limpa depois do tempo definido abaixo.",
    ),
    (
        "A fingerprint (scrambled with a random key kept in ClipCraft's folder) lets copies of a secret be shown by name — without opening the vault when the app starts.",
        "Uma impressão digital (embaralhada com uma chave aleatória na pasta do ClipCraft) permite mostrar cópias de um secret pelo nome — sem abrir o cofre quando o app inicia.",
    ),
    // Settings: Advanced
    ("Bring over from Clipy", "Trazer do Clipy"),
    (
        "Import settings and snippets…",
        "Importar configurações e snippets…",
    ),
    ("Start over", "Começar do zero"),
    ("Restore factory settings…", "Restaurar padrões de fábrica…"),
    (
        "Choose how much to reset; you can save a backup first.",
        "Escolha o quanto restaurar; dá para salvar um backup antes.",
    ),
    ("Clearing the history", "Ao limpar o histórico"),
    (
        "Also clear the system clipboard",
        "Também limpar a área de transferência do sistema",
    ),
    ("Skip one copy", "Pular uma cópia"),
    (
        "Use “Ignore next copy” in the menu-bar menu before copying something you don't want saved.",
        "Use “Ignorar a próxima cópia” no menu da barra de menus antes de copiar algo que você não quer salvar.",
    ),
    ("While choosing an item", "Ao escolher um item"),
    (
        "Hold ⇧ Shift to paste it and then delete it",
        "Segure ⇧ Shift para colar e depois apagar",
    ),
    (
        "Works with Enter and clicks in the window (Shift with a double-click).",
        "Funciona com Enter e cliques na janela (Shift com clique duplo).",
    ),
    // About
    (
        "Temporary items that delete themselves after the time you choose",
        "Itens temporários que se apagam depois do tempo que você escolher",
    ),
    // Tray menu
    (
        "ClipCraft — clipboard history",
        "ClipCraft — histórico da área de transferência",
    ),
    ("History (paused)", "Histórico (pausado)"),
    ("Pause saving", "Pausar o salvamento"),
    ("Ignore next copy", "Ignorar a próxima cópia"),
    ("Open ClipCraft…", "Abrir o ClipCraft…"),
    ("Edit snippets…", "Editar snippets…"),
    ("Quit ClipCraft", "Sair do ClipCraft"),
    // Welcome / import / reset
    ("Welcome to ClipCraft", "Bem-vindo ao ClipCraft"),
    (
        "Your clipboard history, snippets and secrets — on Mac, Windows and Linux.",
        "Seu histórico, snippets e secrets — no Mac, Windows e Linux.",
    ),
    (
        "Clipy's settings file was found, but none of its settings matched ours.",
        "O arquivo de configurações do Clipy foi encontrado, mas nenhuma configuração combinou com as nossas.",
    ),
    (
        "Use these {} settings from Clipy",
        "Usar estas {} configurações do Clipy",
    ),
    (
        "Snippets: in Clipy, open Edit Snippets and use Export, then pick that file here.",
        "Snippets: no Clipy, abra Edit Snippets e use Export, depois escolha esse arquivo aqui.",
    ),
    ("Import snippets file…", "Importar arquivo de snippets…"),
    (
        "Clipy's history can't be brought over: it keeps it in its own database.",
        "O histórico do Clipy não pode ser trazido: ele fica num banco de dados próprio.",
    ),
    ("Start using ClipCraft", "Começar a usar o ClipCraft"),
    (
        "Settings brought over from Clipy",
        "Configurações trazidas do Clipy",
    ),
    (
        "No folders or snippets were found in that file.",
        "Nenhuma pasta ou snippet foi encontrado nesse arquivo.",
    ),
    ("Items to remember", "Itens para lembrar"),
    (
        "Move used items to the top",
        "Levar itens usados para o topo",
    ),
    ("Paste automatically", "Colar automaticamente"),
    ("Show pictures in the menu", "Mostrar imagens no menu"),
    ("Clear history menu item", "Item Limpar histórico no menu"),
    ("Ask before clearing", "Perguntar antes de limpar"),
    ("Color swatches", "Amostras de cor"),
    ("Replace the previous entry", "Substituir a anterior"),
    ("Save repeated copies", "Salvar cópias repetidas"),
    ("Icons in the menu", "Ícones no menu"),
    (
        "Show the menu-bar icon",
        "Mostrar o ícone na barra de menus",
    ),
    ("Remember copied text", "Lembrar texto copiado"),
    ("Remember copied pictures", "Lembrar imagens copiadas"),
    ("Restore factory settings", "Restaurar padrões de fábrica"),
    (
        "Only the settings (keep history, snippets and secrets)",
        "Só as configurações (mantém histórico, snippets e secrets)",
    ),
    ("Settings and the history", "Configurações e o histórico"),
    (
        "Everything, like a fresh install",
        "Tudo, como uma instalação nova",
    ),
    (
        "Also deletes your snippets, saved pictures, and every secret in the system vault. This can't be undone.",
        "Também apaga seus snippets, as imagens guardadas e todos os secrets do cofre do sistema. Não dá para desfazer.",
    ),
    ("Save a backup first…", "Salvar um backup antes…"),
    ("Backup saved", "Backup salvo"),
    ("RESET", "RESTAURAR"),
    ("Type {} to confirm:", "Digite {} para confirmar:"),
    ("Restore", "Restaurar"),
    (
        "Factory settings restored",
        "Padrões de fábrica restaurados",
    ),
    ("an unknown app", "um app desconhecido"),
    ("another app", "outro app"),
    ("Last copy: from {} — saved", "Última cópia: do {} — salva"),
    (
        "Last copy: from {} — not saved ({})",
        "Última cópia: do {} — não salva ({})",
    ),
    ("excluded app", "app ignorado"),
    ("excluded", "ignorado"),
    ("marked short-lived", "marcada como passageira"),
    ("from another device", "de outro aparelho"),
    ("marked confidential", "marcada como confidencial"),
    (
        "Paused: new copies aren't saved",
        "Pausado: novas cópias não são salvas",
    ),
    ("Saving copies again", "Salvando cópias de novo"),
    ("Previous / next tab", "Aba anterior / próxima"),
    ("Go to tab 1–4", "Ir para a aba 1–4"),
    ("Pause or resume saving", "Pausar ou retomar o salvamento"),
    ("Undo delete", "Desfazer exclusão"),
    (
        "Clear the selection or the search, or hide",
        "Limpar a seleção ou a busca, ou ocultar",
    ),
    (
        "Full list: Settings → Shortcuts",
        "Lista completa: Configurações → Atalhos",
    ),
    ("Paste item 1–9", "Colar o item 1–9"),
    ("Copy item 1–9", "Copiar o item 1–9"),
    ("Copy only", "Apenas copiar"),
    ("Pin / unpin", "Fixar / desafixar"),
    ("Show / hide hidden text", "Mostrar / ocultar texto oculto"),
    ("Make temporary / keep", "Tornar temporário / manter"),
    ("Make temporary", "Tornar temporário"),
    ("Folders", "Pastas"),
    ("Move", "Mover"),
    ("New secret", "Novo secret"),
    ("Show / hide", "Mostrar / ocultar"),
    ("Previous / next section", "Seção anterior / próxima"),
    ("Keyboard shortcuts", "Atalhos de teclado"),
    (
        "Everything you copy, ready to paste again: a searchable history, snippets with their own shortcuts, and a safe place for passwords, cards and keys.",
        "Tudo o que você copia, pronto para colar de novo: um histórico com busca, snippets com atalhos próprios e um lugar seguro para senhas, cartões e chaves.",
    ),
    (
        "History is {}% full ({} of {} items; pinned ones don't count).",
        "O histórico está {}% cheio ({} de {} itens; os fixados não contam).",
    ),
    ("{} copies kept since {}.", "{} cópias guardadas desde {}."),
    (
        "Most used: “{}” ({} times).",
        "Mais usado: “{}” ({} vezes).",
    ),
    (
        "Saving is paused: new copies are not saved.",
        "O salvamento está pausado: novas cópias não são salvas.",
    ),
    (
        "Watching the clipboard: new copies are saved.",
        "Observando a área de transferência: novas cópias são salvas.",
    ),
    ("Resume", "Retomar"),
    (
        "Allowed to paste into other apps.",
        "Pode colar em outros apps.",
    ),
    (
        "Not allowed to paste yet: switch on “{}” under Privacy & Security → Accessibility.",
        "Ainda sem permissão para colar: ative “{}” em Privacidade e Segurança → Acessibilidade.",
    ),
    (
        "{} global shortcuts are active; some couldn't be set:",
        "{} atalhos globais estão ativos; alguns não puderam ser definidos:",
    ),
    (
        "{} global shortcuts are active.",
        "{} atalhos globais estão ativos.",
    ),
    ("Secrets are kept in {}.", "Os secrets ficam no {}."),
    (
        "a database (it can't be corrupted by a sudden shutdown)",
        "um banco de dados (não se corrompe com um desligamento repentino)",
    ),
    ("a plain file", "um arquivo simples"),
    (
        "History is saved in {} — {} on disk.",
        "O histórico é salvo em {} — {} em disco.",
    ),
    (
        "Sample data only: nothing is saved.",
        "Só dados de exemplo: nada é salvo.",
    ),
    (
        "ClipCraft starts when you log in.",
        "O ClipCraft abre quando você faz login.",
    ),
    (
        "ClipCraft doesn't start by itself when you log in.",
        "O ClipCraft não abre sozinho quando você faz login.",
    ),
    (
        "Everything stays on this computer: no account and no sync. ClipCraft goes online only to check for updates once a day, sending just its version and your system's name.",
        "Tudo fica neste computador: sem conta e sem sincronização. O ClipCraft só acessa a internet para procurar atualizações uma vez por dia, enviando apenas a versão dele e o nome do seu sistema.",
    ),
    (
        "Everything stays on this computer: no account, no sync, and ClipCraft connects to the internet only when you press “Check for updates”.",
        "Tudo fica neste computador: sem conta, sem sincronização, e o ClipCraft só se conecta à internet quando você clica em “Procurar atualizações”.",
    ),
    (
        "Passwords, card numbers and keys it spots are hidden and delete themselves; they are never written to disk.",
        "Senhas, cartões e chaves detectados ficam ocultos e se apagam sozinhos; nunca vão para o disco.",
    ),
    (
        "Secret values live only in your system's vault. ClipCraft's files hold just their names.",
        "Os valores dos secrets ficam só no cofre do sistema. Os arquivos do ClipCraft guardam apenas os nomes.",
    ),
    (
        "What you copy in the apps on your Exclude list is never saved.",
        "O que você copia nos apps ignorados nunca é salvo.",
    ),
    (
        "A quick pop-up at the pointer, with a preview panel and three ways to search",
        "Um pop-up rápido no ponteiro, com painel de prévia e três jeitos de buscar",
    ),
    (
        "Secrets kept in your system's vault, shown only by name",
        "Secrets guardados no cofre do sistema, mostrados só pelo nome",
    ),
    (
        "Snippets that hold text or pictures, with a shortcut per folder and per snippet",
        "Snippets com texto ou imagem, com atalho por pasta e por snippet",
    ),
    (
        "Themes, accent colors, density and interface size",
        "Temas, cores de destaque, densidade e tamanho da interface",
    ),
    (
        "The same app on macOS, Windows and Linux, in English and Portuguese",
        "O mesmo app no macOS, Windows e Linux, em inglês e português",
    ),
    ("Open the data folder", "Abrir a pasta de dados"),
    ("Copy support details", "Copiar detalhes para suporte"),
    (
        "Version, system and settings summary — never what you copied",
        "Versão, sistema e resumo das configurações — nunca o que você copiou",
    ),
    ("Support details copied", "Detalhes para suporte copiados"),
    ("Show the welcome again", "Mostrar as boas-vindas de novo"),
    ("History / Snippets", "Histórico / Snippets"),
    ("Preview panel", "Painel de prévia"),
    ("Close", "Fechar"),
    ("Add to snippets", "Adicionar aos snippets"),
    (
        "Show each action's shortcut as a badge on its button",
        "Mostrar o atalho de cada ação como um selo no botão",
    ),
    (
        "Show a strip at the bottom listing the screen's shortcuts",
        "Mostrar uma faixa embaixo com os atalhos da tela",
    ),
    (
        "The strip is part of the window: it never opens over other windows or dialogs.",
        "A faixa faz parte da janela: nunca abre por cima de outras janelas ou diálogos.",
    ),
    ("Key", "Tecla"),
    (
        "Pick ⌃, ⌥ or ⌘ and a key.",
        "Escolha ⌃, ⌥ ou ⌘ e uma tecla.",
    ),
    ("Use this shortcut", "Usar este atalho"),
    ("All snippets", "Todos os snippets"),
    // The snippet folder made when there is none (a secret's date uses "Saved on").
    ("Saved", "Salvos"),
    ("Untitled", "Sem título"),
    ("Folder", "Pasta"),
    ("Search snippets", "Buscar snippets"),
    ("Shortcut to open them", "Atalho para abrir"),
    (
        "Shortcut to open this folder",
        "Atalho para abrir esta pasta",
    ),
    (
        "Shortcut to paste this snippet",
        "Atalho para colar este snippet",
    ),
    ("In the menu and pop-up", "No menu e no pop-up"),
    ("Choose a folder", "Escolha uma pasta"),
    ("New folder…", "Nova pasta…"),
    ("Added to “{}”", "Adicionado em “{}”"),
    (
        "{}: {} is already used by another shortcut",
        "{}: {} já está em uso por outro atalho",
    ),
    (
        "Snippet folders and single snippets get their own shortcuts on the Snippets screen.",
        "Pastas de snippets e snippets individuais ganham atalhos próprios na tela Snippets.",
    ),
    ("Discover them", "Descobrir"),
    ("Code", "Código"),
    ("Show as code", "Mostrar como código"),
    ("Show as", "Mostrar como"),
    ("Plain text", "Texto simples"),
    ("Detect automatically", "Detectar automaticamente"),
    ("Format", "Formatar"),
    ("Formatted", "Formatado"),
    ("Already tidy", "Já está arrumado"),
    (
        "Turn it into code first (Show as code)",
        "Transforme em código primeiro (Mostrar como código)",
    ),
    ("Shown as {} code", "Mostrando como código {}"),
    ("Shown as plain text", "Mostrando como texto simples"),
    (
        "Couldn't tell the language — choose one in “Show as code”",
        "Não deu para reconhecer a linguagem — escolha uma em “Mostrar como código”",
    ),
    (
        "Couldn't tell the language — choose one in “Show as”",
        "Não deu para reconhecer a linguagem — escolha uma em “Mostrar como”",
    ),
    (
        "Show this text with code colors in the language you choose. The text itself doesn't change.",
        "Mostra este texto com as cores de código da linguagem escolhida. O texto em si não muda.",
    ),
    ("Code / plain text", "Código / texto simples"),
    ("Format code", "Formatar código"),
    (
        "Re-indents the whole document (it must be valid JSON).",
        "Refaz o recuo do documento inteiro (precisa ser um JSON válido).",
    ),
    (
        "Upper-cases keywords and puts each clause on its own line.",
        "Põe as palavras-chave em maiúsculas e cada cláusula numa linha.",
    ),
    (
        "Re-indents by { } and tidies spaces at line ends.",
        "Refaz o recuo pelas chaves { } e limpa espaços no fim das linhas.",
    ),
    (
        "Tidies spaces and blank lines; indentation is left as it is.",
        "Limpa espaços e linhas em branco; o recuo fica como está.",
    ),
    (
        "Tidies spaces at line ends and extra blank lines.",
        "Limpa espaços no fim das linhas e linhas em branco sobrando.",
    ),
    (
        "Any text in the history or in a snippet can be shown as code, with colors for the language you choose. Use “Show as code” on the item.",
        "Qualquer texto do histórico ou de um snippet pode ser mostrado como código, com as cores da linguagem que você escolher. Use “Mostrar como código” no item.",
    ),
    (
        "Mark what I copy as code when it looks like code",
        "Marcar o que eu copio como código quando parecer código",
    ),
    (
        "The language used when you turn a text into code. You can always pick another one on the item.",
        "A linguagem usada quando você transforma um texto em código. Dá para escolher outra no próprio item.",
    ),
    ("Indent with", "Recuo de"),
    ("{} spaces", "{} espaços"),
    (
        "Format automatically when a text is turned into code",
        "Formatar automaticamente quando um texto virar código",
    ),
    (
        "JSON is re-indented, SQL gets upper-case keywords and one clause per line, languages with { } are re-indented, and the others are only tidied (Python keeps its indentation).",
        "JSON ganha recuo novo, SQL fica com palavras-chave em maiúsculas e uma cláusula por linha, linguagens com { } têm o recuo refeito, e as outras só são arrumadas (Python mantém o recuo).",
    ),
    ("Default language", "Linguagem padrão"),
    ("Description", "Descrição"),
    (
        "Optional — what this snippet is for",
        "Opcional — para que serve este snippet",
    ),
    (
        "In the quick pop-up it opens beside the list after you rest on the snippet for a moment.",
        "No pop-up rápido ela abre ao lado da lista depois que você fica um instante parado no snippet.",
    ),
    ("Snippet description", "Descrição do snippet"),
    (
        "Open it beside the list after",
        "Abrir ao lado da lista depois de",
    ),
    ("Never", "Nunca"),
    ("{} s", "{} s"),
    (
        "When you rest on a snippet that has a description, a side panel opens with it and closes again when you move on. With the preview panel on, the description is there right away.",
        "Quando você para num snippet que tem descrição, um painel lateral abre com ela e fecha de novo quando você segue adiante. Com o painel de prévia ligado, a descrição aparece na hora.",
    ),
    // 0.2: messages (success, info, error)
    ("Couldn't bring it back.", "Não deu para trazer de volta."),
    (
        "Couldn't read this secret from the system vault.",
        "Não deu para ler este secret no cofre do sistema.",
    ),
    (
        "That picture is missing from ClipCraft's files.",
        "Essa imagem sumiu dos arquivos do ClipCraft.",
    ),
    (
        "This item can't be a snippet: only text and pictures can.",
        "Este item não pode virar snippet: só textos e imagens podem.",
    ),
    (
        "Couldn't format it: the code may have a mistake.",
        "Não deu para formatar: o código pode ter um erro.",
    ),
    (
        "Couldn't reach the clipboard. Try again in a moment.",
        "Não deu para acessar a área de transferência. Tente de novo daqui a pouco.",
    ),
    (
        "Couldn't import that file.",
        "Não deu para importar esse arquivo.",
    ),
    (
        "Couldn't export the snippets. Try another folder.",
        "Não deu para exportar os snippets. Tente outra pasta.",
    ),
    (
        "Couldn't delete the secret from the system vault.",
        "Não deu para apagar o secret do cofre do sistema.",
    ),
    (
        "Couldn't save the backup. Try another folder.",
        "Não deu para salvar o backup. Tente outra pasta.",
    ),
    // #128: writes that fail are said, not dropped
    (
        "Couldn't export the history. Try another folder.",
        "Não deu para exportar o histórico. Tente outra pasta.",
    ),
    (
        "Couldn't save your changes. ClipCraft will keep trying.",
        "Não deu para salvar suas mudanças. O ClipCraft vai continuar tentando.",
    ),
    (
        "Couldn't turn off “Start ClipCraft when I log in”.",
        "Não deu para desligar “Abrir o ClipCraft ao fazer login”.",
    ),
    (
        "Couldn't read {}. It is left as it is, and changes to it aren't saved until ClipCraft restarts.",
        "Não deu para ler {}. O arquivo fica como está, e as mudanças nele não são salvas até o ClipCraft reiniciar.",
    ),
    (
        "This history was saved by a newer ClipCraft. It is left as it is, and this session's history isn't saved. Update ClipCraft to use it, or use “Start fresh…” in History.",
        "Este histórico foi salvo por um ClipCraft mais novo. Ele fica como está, e o histórico desta sessão não é salvo. Atualize o ClipCraft para usá-lo, ou use “Recomeçar…” no Histórico.",
    ),
    // #137: a way out of a history.db that can't be used
    (
        "Couldn't read history.db. It is left as it is, and new copies aren't saved. To keep them, use “Start fresh…” in History.",
        "Não deu para ler history.db. O arquivo fica como está, e as novas cópias não são salvas. Para guardá-las, use “Recomeçar…” no Histórico.",
    ),
    ("Couldn't read the history.", "Histórico ilegível."),
    ("From a newer ClipCraft.", "Histórico de versão nova."),
    ("Start fresh…", "Recomeçar…"),
    (
        "Set the old history aside and start fresh?",
        "Guardar o histórico antigo à parte e recomeçar?",
    ),
    (
        "Set the old history aside and start fresh…",
        "Guardar o histórico antigo à parte e recomeçar…",
    ),
    ("Set aside and start fresh", "Guardar à parte e recomeçar"),
    (
        "The history in your data folder was saved by a newer ClipCraft, so this one can't use it and new copies aren't saved.",
        "O histórico da sua pasta de dados foi salvo por um ClipCraft mais novo, então este não consegue usá-lo e as novas cópias não são salvas.",
    ),
    (
        "The history in your data folder (history.db) couldn't be read, so new copies aren't saved.",
        "Não deu para ler o histórico da sua pasta de dados (history.db), então as novas cópias não são salvas.",
    ),
    (
        "The old file is kept: it is renamed to {} in the same folder. Nothing is deleted. A new history starts with what you copied since ClipCraft opened.",
        "O arquivo antigo é mantido: ele passa a se chamar {} na mesma pasta. Nada é apagado. Um novo histórico começa com o que você copiou desde que o ClipCraft abriu.",
    ),
    (
        "To go back to the old history later, see “If your history can't be read” in the README.",
        "Para voltar ao histórico antigo depois, veja “If your history can't be read” no README.",
    ),
    (
        "Started a new history. The old one is kept as {}.",
        "Um novo histórico começou. O antigo foi mantido como {}.",
    ),
    (
        "Couldn't set the old history aside and start fresh.",
        "Não deu para guardar o histórico antigo à parte e recomeçar.",
    ),
    ("History file", "Arquivo do histórico"),
    (
        "The saved history can't be used, so new copies aren't saved. Set it aside to start a new one: the old file is kept and renamed, and nothing is deleted.",
        "O histórico salvo não pode ser usado, então as novas cópias não são salvas. Guarde-o à parte para começar um novo: o arquivo antigo é mantido com outro nome, e nada é apagado.",
    ),
    // Tours: practice mode (docs/specs/tours.md §7.2)
    (
        "You're practising with sample items. Nothing here changes your real history.",
        "Você está praticando com itens de exemplo. Nada aqui muda o seu histórico de verdade.",
    ),
    (
        "You're practising, so settings can't be changed. Leave the tour to change them.",
        "Você está praticando, então as configurações não podem ser mudadas. Saia do tour para mudá-las.",
    ),
    ("Leave tour", "Sair do tour"),
    (
        "Practice mode — sample items only",
        "Modo de prática — só itens de exemplo",
    ),
    ("ClipCraft — Practice", "ClipCraft — Prática"),
    ("Sample", "Exemplo"),
    ("{}, sample", "{}, exemplo"),
    ("Practice: nothing was pasted", "Prática: nada foi colado"),
    (
        "Not available while you practise",
        "Indisponível enquanto você pratica",
    ),
    // 0.2: welcome in three steps
    ("Copy as you always do", "Copie como sempre"),
    (
        "Then open ClipCraft to get it back. Set a shortcut to open it from any app:",
        "Depois abra o ClipCraft para recuperar. Defina um atalho para abri-lo de qualquer app:",
    ),
    ("Then press", "Depois aperte"),
    (
        "in any app to get it back.",
        "em qualquer app para recuperar.",
    ),
    ("Change", "Mudar"),
    (
        "Let ClipCraft paste for you",
        "Deixe o ClipCraft colar para você",
    ),
    (
        "macOS asks for this once. Without it, choosing an item only copies it, and you press ⌘V yourself.",
        "O macOS pede isso uma vez. Sem essa permissão, escolher um item só copia, e você aperta ⌘V.",
    ),
    ("Private by default", "Privado desde o início"),
    (
        "Spotting passwords and card numbers is off. Switch it on in Settings → Privacy & secrets.",
        "Detectar senhas e números de cartão está desligado. Ligue em Configurações → Privacidade.",
    ),
    (
        "Passwords and card numbers you copy are spotted, hidden, and removed after {} s.",
        "Senhas e números de cartão que você copia são detectados, escondidos e apagados depois de {} s.",
    ),
    (
        "Passwords and card numbers you copy are spotted and never saved.",
        "Senhas e números de cartão que você copia são detectados e nunca guardados.",
    ),
    (
        "Passwords and card numbers you copy are spotted, hidden, and never written to disk.",
        "Senhas e números de cartão que você copia são detectados, escondidos e nunca gravados no disco.",
    ),
    (
        "Bring my Clipy settings over",
        "Trazer minhas configurações do Clipy",
    ),
    // 0.2: closing the window keeps ClipCraft running
    ("ClipCraft is still running", "O ClipCraft continua rodando"),
    (
        "Find it in the menu bar, or press {} in any app.",
        "Para abri-lo, clique no ícone na barra de menus ou aperte {} em qualquer app.",
    ),
    (
        "Find it in the tray, or press {} in any app.",
        "Para abri-lo, clique no ícone na bandeja ou aperte {} em qualquer app.",
    ),
    (
        "Find it in the menu bar.",
        "Para abri-lo, clique no ícone na barra de menus.",
    ),
    (
        "Find it in the tray.",
        "Para abri-lo, clique no ícone na bandeja.",
    ),
    (
        "Press {} in any app to open it again.",
        "Aperte {} em qualquer app para abri-lo de novo.",
    ),
    (
        "Open ClipCraft again to bring the window back.",
        "Abra o ClipCraft de novo para a janela voltar.",
    ),
    (
        "It keeps saving what you copy. To change this, see Settings → General → Window.",
        "Ele continua guardando o que você copia. Para mudar isso, veja Configurações → Geral → Janela.",
    ),
    ("Got it", "Entendi"),
    (
        "Keep ClipCraft running in the menu bar when I close the window",
        "Manter o ClipCraft rodando na barra de menus quando eu fechar a janela",
    ),
    (
        "Keep ClipCraft running in the tray when I close the window",
        "Manter o ClipCraft rodando na bandeja quando eu fechar a janela",
    ),
    (
        "Start hidden in the menu bar",
        "Iniciar escondido na barra de menus",
    ),
    ("Start hidden in the tray", "Iniciar escondido na bandeja"),
    // 0.2: empty states
    ("Nothing copied yet", "Nada copiado ainda"),
    (
        "Copy anything. Then press this shortcut in any app to get it back:",
        "Copie qualquer coisa. Depois aperte este atalho em qualquer app para recuperar:",
    ),
    (
        "Copy anything. Then open ClipCraft to get it back.",
        "Copie qualquer coisa. Depois abra o ClipCraft para recuperar.",
    ),
    (
        "Pick an item to see it here.",
        "Escolha um item para vê-lo aqui.",
    ),
    (
        "Nothing matches “{}” in {}",
        "Nada encontrado para “{}” em {}",
    ),
    ("Nothing matches “{}”", "Nada encontrado para “{}”"),
    ("Nothing in {}", "Nada em {}"),
    ("Nothing here", "Nada aqui"),
    ("Show all", "Mostrar tudo"),
    ("No snippets here yet", "Nenhum snippet aqui ainda"),
    (
        "Make one, or use “Add to snippets” on a history item.",
        "Crie um ou use “Adicionar aos snippets” num item do histórico.",
    ),
    ("Search all folders", "Buscar em todas as pastas"),
    (
        "Copy anything in any app and it shows up here.",
        "Copie qualquer coisa em qualquer app e ela aparece aqui.",
    ),
    (
        "Make them on the Snippets screen of the full window.",
        "Crie os snippets na tela Snippets da janela completa.",
    ),
    // 0.3: the main button does what Enter does (#27), the preview's "More" (#28)
    ("Copy it without pasting", "Copiar sem colar"),
    ("More actions", "Mais ações"),
    ("code|Language", "Linguagem"),
    // 0.3: time left on a temporary item (#39)
    ("{} min", "{} min"),
    ("{} h", "{} h"),
    // 0.3: dates (#38): "Today 20:37", "24 de nov. de 2026"
    ("Today {}", "Hoje {}"),
    ("Yesterday {}", "Ontem {}"),
    ("date|{} {} {}", "{} de {} de {}"),
    ("month|Jan", "jan."),
    ("month|Feb", "fev."),
    ("month|Mar", "mar."),
    ("month|Apr", "abr."),
    ("month|May", "mai."),
    ("month|Jun", "jun."),
    ("month|Jul", "jul."),
    ("month|Aug", "ago."),
    ("month|Sep", "set."),
    ("month|Oct", "out."),
    ("month|Nov", "nov."),
    ("month|Dec", "dez."),
    // 0.3: Settings reorganized (#29), About (#30), "Change value…" for secrets (#61), #40
    (
        "Works from any app. Click the box and press the keys you want.",
        "Funciona em qualquer app. Clique na caixa e pressione as teclas que quiser.",
    ),
    (
        "How the search box finds things in History, Snippets and the pop-up.",
        "Como a busca encontra as coisas no Histórico, nos Snippets e no pop-up.",
    ),
    ("Smart (recommended)", "Inteligente (recomendado)"),
    ("Exact words", "Palavras exatas"),
    ("Letters in order", "Letras em ordem"),
    ("Pattern (for experts)", "Padrão (para especialistas)"),
    (
        "Finds the words just as you type them.",
        "Encontra as palavras do jeito que você digita.",
    ),
    (
        "Looks for the exact words first, then for close matches.",
        "Procura primeiro as palavras exatas, depois as parecidas.",
    ),
    (
        "Whether the shortcut opens the pop-up or the full window, and how search works, are set in General.",
        "Se o atalho abre o pop-up ou a janela completa, e como a busca funciona, ficam em Geral.",
    ),
    ("Pictures in the list", "Imagens na lista"),
    ("Medium", "Médio"),
    ("Custom ({} px)", "Personalizado ({} px)"),
    ("Tidying", "Arrumação"),
    ("Details", "Detalhes"),
    (
        "When you copy something that looks like a password, a card number or a key, ClipCraft hides it and deletes it after the time you set below.",
        "Quando você copia algo que parece uma senha, um número de cartão ou uma chave, o ClipCraft esconde e apaga depois do tempo definido abaixo.",
    ),
    (
        "These temporary items stay in memory only: they are never saved to disk.",
        "Esses itens temporários ficam só na memória: nunca são gravados no disco.",
    ),
    (
        "A secret's value is kept in your system's vault, and ClipCraft shows only its name.",
        "O valor de um secret fica no cofre do sistema, e o ClipCraft mostra só o nome dele.",
    ),
    ("Don't save text like this", "Não salvar textos assim"),
    (
        "Wherever you copy it from.",
        "Não importa de onde você copie.",
    ),
    (
        "6-digit codes, like 482913 (one-time codes)",
        "Códigos de 6 dígitos, como 482913 (códigos de uso único)",
    ),
    (
        "Long numbers (10 digits or more)",
        "Números longos (10 dígitos ou mais)",
    ),
    ("Anything containing:", "Qualquer coisa que contenha:"),
    ("password, PIN", "senha, PIN"),
    (
        "Separate words with commas. Capital letters don't matter.",
        "Separe as palavras com vírgulas. Maiúsculas e minúsculas tanto faz.",
    ),
    ("Advanced pattern", "Padrão avançado"),
    (
        "For experts: copies that match any of these regular expressions are never saved.",
        "Para especialistas: cópias que combinam com alguma destas expressões regulares nunca são salvas.",
    ),
    ("Version {} · {}", "Versão {} · {}"),
    ("64-bit Intel or AMD", "Intel ou AMD de 64 bits"),
    ("32-bit Intel or AMD", "Intel ou AMD de 32 bits"),
    ("64-bit ARM", "ARM de 64 bits"),
    ("Change value…", "Mudar valor…"),
    (
        "Save a new value under the same name",
        "Guardar um valor novo com o mesmo nome",
    ),
    ("Change the value of “{}”", "Mudar o valor de “{}”"),
    (
        "The new value replaces the old one in {}. The name and everything else stay.",
        "O valor novo substitui o antigo em: {}. O nome e todo o resto continuam.",
    ),
    ("New value", "Valor novo"),
    ("Save new value", "Salvar valor novo"),
    (
        "Replace the value saved in {}?",
        "Substituir o valor guardado em: {}?",
    ),
    (
        "The old value can't be brought back. The name, the pin and the history entry stay as they are.",
        "O valor antigo não pode ser recuperado. O nome, o fixado e o item no histórico continuam como estão.",
    ),
    ("Replace value", "Substituir valor"),
    ("Changed the value of “{}”", "Valor de “{}” mudado"),
    (
        "Couldn't save the new value in the system vault.",
        "Não deu para guardar o valor novo no cofre do sistema.",
    ),
    ("Added {} with {}.", "{} e {} adicionados."),
    ("{} folder", "{} pasta"),
    ("{} folders", "{} pastas"),
    ("{} snippet", "{} snippet"),
    ("{} snippets", "{} snippets"),
    (
        "Every key of the pop-up is in the keyboard shortcuts list.",
        "Todas as teclas do pop-up estão na lista de atalhos de teclado.",
    ),
    ("Show keyboard shortcuts", "Ver atalhos de teclado"),
    // Update check (#74)
    ("Updates", "Atualizações"),
    ("Screen sharing", "Compartilhamento de tela"),
    (
        "Hide ClipCraft from screen sharing and recordings",
        "Ocultar o ClipCraft do compartilhamento de tela e das gravações",
    ),
    (
        "The window and the pop-up don't show in screen sharing, recordings or your own screenshots.",
        "A janela e o pop-up não aparecem no compartilhamento de tela, nas gravações nem nas suas próprias capturas de tela.",
    ),
    (
        "Not available on Linux: X11 and Wayland let any program that shares or records the screen see every window, and a window can't opt out.",
        "Indisponível no Linux: o X11 e o Wayland deixam qualquer programa que compartilha ou grava a tela ver todas as janelas, e uma janela não pode se excluir.",
    ),
    (
        "Hiding ClipCraft from screen sharing isn't available on this system.",
        "Ocultar o ClipCraft do compartilhamento de tela não está disponível neste sistema.",
    ),
    (
        "ClipCraft is hidden from screen sharing and recordings.",
        "O ClipCraft está oculto do compartilhamento de tela e das gravações.",
    ),
    (
        "Couldn't hide ClipCraft from screen sharing and recordings.",
        "Não foi possível ocultar o ClipCraft do compartilhamento de tela e das gravações.",
    ),
    ("Sharing your screen?", "Vai compartilhar a tela?"),
    (
        "Hide ClipCraft from screen sharing and recordings in Settings → Privacy & secrets.",
        "Oculte o ClipCraft do compartilhamento de tela e das gravações em Configurações → Privacidade e secrets.",
    ),
    (
        "Hide ClipCraft from screen sharing and recordings in Settings → Privacy & secrets. Not available on Linux.",
        "Oculte o ClipCraft do compartilhamento de tela e das gravações em Configurações → Privacidade e secrets. Indisponível no Linux.",
    ),
    ("Check for updates", "Procurar atualizações"),
    (
        "Check for updates automatically",
        "Procurar atualizações automaticamente",
    ),
    ("Checking for updates…", "Procurando atualizações…"),
    (
        "ClipCraft is up to date (version {}).",
        "O ClipCraft está atualizado (versão {}).",
    ),
    (
        "No update information is published yet.",
        "Ainda não há informações de atualização publicadas.",
    ),
    (
        "Couldn't check for updates. Try again later.",
        "Não foi possível procurar atualizações. Tente de novo mais tarde.",
    ),
    (
        "ClipCraft checks for updates once a day.",
        "O ClipCraft procura atualizações uma vez por dia.",
    ),
    (
        "Automatic update checks are off.",
        "A busca automática de atualizações está desligada.",
    ),
    ("Version {} is available", "A versão {} está disponível"),
    ("Version {} is available…", "A versão {} está disponível…"),
    ("You have version {}.", "Você tem a versão {}."),
    ("Last checked {}.", "Última busca: {}."),
    ("Open the release page", "Abrir a página da versão"),
    (
        "A new version of ClipCraft is available",
        "Há uma nova versão do ClipCraft disponível",
    ),
    (
        "Once a day ClipCraft asks GitHub whether a newer version is out. It sends only its version and the name of your system, never what you copy. “Check for updates” in About and in the menu still works when this is off.",
        "Uma vez por dia o ClipCraft pergunta ao GitHub se há uma versão mais nova. Ele envia apenas a versão dele e o nome do seu sistema, nunca o que você copia. “Procurar atualizações”, em Sobre e no menu, continua funcionando quando isto está desligado.",
    ),
    (
        "ClipCraft checks for updates once a day, sending only its version and your system's name. You can turn this off in Settings → Privacy & secrets.",
        "O ClipCraft procura atualizações uma vez por dia, enviando apenas a versão dele e o nome do seu sistema. Você pode desligar isso em Configurações → Privacidade e secrets.",
    ),
    (
        "Automatic update checks are off. You can turn them on in Settings → Privacy & secrets.",
        "A busca automática de atualizações está desligada. Você pode ligá-la em Configurações → Privacidade e secrets.",
    ),
    // Download and install an update (#75)
    ("Download and install", "Baixar e instalar"),
    ("Try again", "Tentar de novo"),
    ("Restart to update", "Reiniciar para atualizar"),
    ("Open the package", "Abrir o pacote"),
    ("Open the disk image", "Abrir a imagem de disco"),
    (
        "Couldn't open the downloaded file.",
        "Não foi possível abrir o arquivo baixado.",
    ),
    (
        "Downloading version {}… {} of {}",
        "Baixando a versão {}… {} de {}",
    ),
    ("Downloading version {}… {}", "Baixando a versão {}… {}"),
    ("Checking the download…", "Conferindo o download…"),
    ("Getting version {} ready…", "Preparando a versão {}…"),
    (
        "Version {} is downloaded and checked. ClipCraft restarts to finish.",
        "A versão {} foi baixada e conferida. O ClipCraft reinicia para terminar.",
    ),
    (
        "Version {} is downloaded and checked. Open the package to install it with your system's software installer.",
        "A versão {} foi baixada e conferida. Abra o pacote para instalar com o instalador de programas do seu sistema.",
    ),
    (
        "Version {} is downloaded and checked, but ClipCraft can't replace itself in {}. Open the disk image and drag ClipCraft to Applications.",
        "A versão {} foi baixada e conferida, mas o ClipCraft não consegue se substituir em {}. Abra a imagem de disco e arraste o ClipCraft para Aplicativos.",
    ),
    (
        "Version {} is downloaded and checked. This copy of ClipCraft isn't an installed app, so open the disk image and drag ClipCraft to Applications.",
        "A versão {} foi baixada e conferida. Esta cópia do ClipCraft não é um app instalado, então abra a imagem de disco e arraste o ClipCraft para Aplicativos.",
    ),
    ("Restarting to update…", "Reiniciando para atualizar…"),
    (
        "Download cancelled. Nothing was installed.",
        "Download cancelado. Nada foi instalado.",
    ),
    (
        "Your history, snippets, secrets and settings stay as they are.",
        "Seu histórico, snippets, secrets e configurações continuam como estão.",
    ),
    (
        "Afterwards macOS will probably ask you once more to allow pasting (Privacy & Security → Accessibility) and to let ClipCraft use its keychain items, because this copy is signed differently from the new version. Later updates should keep these permissions.",
        "Depois, o macOS provavelmente vai pedir mais uma vez para permitir colar (Privacidade e Segurança → Acessibilidade) e para deixar o ClipCraft usar os itens dele no Keychain, porque esta cópia é assinada de forma diferente da versão nova. As próximas atualizações devem manter essas permissões.",
    ),
    (
        "macOS should keep ClipCraft's permission to paste and its keychain access: the new version is signed with the same ClipCraft certificate as this one. If it asks again, allow it once more under Privacy & Security → Accessibility.",
        "O macOS deve manter a permissão do ClipCraft para colar e o acesso aos itens dele no Keychain: a versão nova é assinada com o mesmo certificado do ClipCraft que esta. Se ele pedir de novo, permita mais uma vez em Privacidade e Segurança → Acessibilidade.",
    ),
    (
        "Or in a terminal: sudo apt install {}",
        "Ou num terminal: sudo apt install {}",
    ),
    (
        "To install it, download it from the release page.",
        "Para instalar, baixe pela página da versão.",
    ),
    (
        "There's no download of this version for your system. Get it from the release page.",
        "Esta versão não tem download para o seu sistema. Pegue pela página da versão.",
    ),
    (
        "This version has no published checksum for your system's download, so nothing was downloaded or installed.",
        "Esta versão não tem checksum publicado para o download do seu sistema, então nada foi baixado nem instalado.",
    ),
    (
        "The published checksums can't be read, so nothing was installed.",
        "Não deu para ler os checksums publicados, então nada foi instalado.",
    ),
    (
        "This version's checksums aren't signed, so nothing was downloaded or installed. To update, download it yourself from the release page.",
        "Os checksums desta versão não estão assinados, então nada foi baixado nem instalado. Para atualizar, baixe você mesmo pela página da versão.",
    ),
    (
        "This version's checksums aren't signed with a ClipCraft release key, so nothing was downloaded or installed. To update, download it yourself from the release page.",
        "Os checksums desta versão não estão assinados com uma chave de release do ClipCraft, então nada foi baixado nem instalado. Para atualizar, baixe você mesmo pela página da versão.",
    ),
    (
        "The download didn't match its published checksum, so it was deleted. Nothing was installed.",
        "O download não bateu com o checksum publicado, então foi apagado. Nada foi instalado.",
    ),
    (
        "The download stopped: there's no connection. Nothing was installed. Try again later.",
        "O download parou: não há conexão. Nada foi instalado. Tente de novo mais tarde.",
    ),
    (
        "The download stopped: the connection stalled. Nothing was installed. Try again later.",
        "O download parou: a conexão travou. Nada foi instalado. Tente de novo mais tarde.",
    ),
    (
        "The download stopped: GitHub answered {}. Nothing was installed. Try again later.",
        "O download parou: o GitHub respondeu {}. Nada foi instalado. Tente de novo mais tarde.",
    ),
    (
        "The download pointed somewhere other than GitHub, so it was stopped. Nothing was installed.",
        "O download apontou para fora do GitHub, então foi interrompido. Nada foi instalado.",
    ),
    (
        "The download wasn't the size the release says, so it was deleted. Nothing was installed.",
        "O download não tinha o tamanho que a versão informa, então foi apagado. Nada foi instalado.",
    ),
    (
        "Couldn't save the download ({}). Nothing was installed.",
        "Não foi possível salvar o download ({}). Nada foi instalado.",
    ),
    (
        "Couldn't get the update ready ({}). Your current version is unchanged.",
        "Não foi possível preparar a atualização ({}). A sua versão atual não mudou.",
    ),
    (
        "Couldn't start the update ({}). Your current version is unchanged.",
        "Não foi possível iniciar a atualização ({}). A sua versão atual não mudou.",
    ),
    // Slate P1
    ("System", "Sistema"),
    ("Midnight", "Meia-noite"),
    ("Sepia", "Sépia"),
    ("Forest", "Floresta"),
    ("High contrast", "Alto contraste"),
    (
        "This theme has its own accent.",
        "Este tema tem sua própria cor.",
    ),
    // Slate P2
    ("Show more", "Mostrar mais"),
    ("Show less", "Mostrar menos"),
    ("Fix…", "Resolver…"),
    ("Default", "Padrão"),
    ("Recent", "Recentes"),
    ("Search history", "Buscar no histórico"),
    ("Not allowed to paste yet", "Ainda sem permissão para colar"),
    (
        "Paused. New copies aren't saved.",
        "Pausado. Novas cópias não são salvas.",
    ),
    (
        "Global shortcuts are unavailable",
        "Atalhos globais não estão disponíveis",
    ),
    ("On", "Ligado"),
    // The components gallery (CLIPCRAFT_GALLERY)
    ("Notes", "Notas"),
    (
        "Buttons: one filled accent button per window; delete is a neutral icon at rest",
        "Botões: um botão preenchido na cor de destaque por janela; apagar é um ícone neutro em repouso",
    ),
    (
        "States (Default, Hover, Pressed / selected, Focus, Disabled)",
        "Estados (padrão, sob o ponteiro, pressionado / selecionado, foco, desativado)",
    ),
    ("Hover", "Sob o ponteiro"),
    ("Pressed", "Pressionado"),
    ("Focus", "Foco"),
    ("Disabled", "Desativado"),
    ("Fields", "Campos"),
    ("Not a valid pattern: missing }", "Padrão inválido: falta }"),
    ("Choices", "Opções"),
    (
        "Mask passwords and card numbers",
        "Mascarar senhas e números de cartão",
    ),
    (
        "History shows them as dots until you reveal them.",
        "O histórico os mostra como pontos até você revelá-los.",
    ),
    ("Nothing", "Nada"),
    ("Folder options", "Opções da pasta"),
    (
        "Badges, keycaps, shortcut badge, status lines",
        "Etiquetas, teclas, etiqueta de atalho, linhas de estado",
    ),
    ("Sidebar and rows", "Barra lateral e linhas"),
    (
        "Banner, menu, toasts, dialog",
        "Faixa, menu, avisos, diálogo",
    ),
    // Slate P3
    ("{} item", "{} item"),
    ("{} items", "{} itens"),
    ("{} secret", "{} secret"),
    ("{} secrets", "{} secrets"),
    ("shortcut {}", "atalho {}"),
    (
        "↑ ↓ to move, Return to paste",
        "↑ ↓ para mover, Return para colar",
    ),
    (
        "↑ ↓ to move, Return to copy",
        "↑ ↓ para mover, Return para copiar",
    ),
    (
        "↑ ↓ to move, Enter to paste",
        "↑ ↓ para mover, Enter para colar",
    ),
    (
        "↑ ↓ to move, Enter to copy",
        "↑ ↓ para mover, Enter para copiar",
    ),
    ("Filter", "Filtro"),
    ("Settings section", "Seção das configurações"),
    // Slate P5
    ("never", "nunca"),
    ("now", "agora"),
    ("{} d", "{} d"),
    (
        "Secrets are stored in {}, not in ClipCraft's files.",
        "Os secrets ficam no {}, não nos arquivos do ClipCraft.",
    ),
    ("No secrets yet", "Nenhum secret ainda"),
    ("No matches", "Nenhum resultado"),
    (
        "Delete this secret? You can't undo this.",
        "Apagar este secret? Não dá para desfazer.",
    ),
    ("Delete secret", "Apagar secret"),
    ("Secret value, shown", "Valor do secret, à mostra"),
    ("Secret value, hidden", "Valor do secret, oculto"),
    ("Times used", "Vezes usado"),
    (
        "Delete this folder? You can't undo this.",
        "Apagar esta pasta? Não dá para desfazer.",
    ),
    (
        "Delete this folder and its snippets? You can't undo this.",
        "Apagar esta pasta e os snippets dela? Não dá para desfazer.",
    ),
    ("No folders yet", "Nenhuma pasta ainda"),
    (
        "Snippets that hold text or pictures, with a shortcut per folder and per snippet.",
        "Snippets com texto ou imagem, com atalho por pasta e por snippet.",
    ),
    ("No snippets in this folder", "Nenhum snippet nesta pasta"),
    (
        "Show in the menu-bar menu and the snippets pop-up",
        "Mostrar no menu da barra de menus e no pop-up de snippets",
    ),
    (
        "Show in the tray menu and the snippets pop-up",
        "Mostrar no menu da bandeja e no pop-up de snippets",
    ),
    (
        "Delete this snippet? You can undo it for a few seconds.",
        "Apagar este snippet? Dá para desfazer por alguns segundos.",
    ),
    ("Insert", "Inserir"),
    // Slate P4
    ("From", "Origem"),
    ("Keep", "Manter"),
    ("Link", "Link"),
    ("Secret", "Secret"),
    (
        "macOS is blocking paste. Items are copied; press ⌘V yourself.",
        "O macOS está bloqueando a colagem. Os itens são copiados; aperte ⌘V você mesmo.",
    ),
    (
        "This can't be undone. What is on the system clipboard now is cleared too.",
        "Não dá para desfazer. O que está agora na área de transferência do sistema também é apagado.",
    ),
    (
        "The secret itself stays saved in Secrets. When you copy a secret it never enters the history.",
        "O secret continua salvo em Secrets. Quando você copia um secret, ele nunca entra no histórico.",
    ),
    // Slate P6
    ("Shortcut", "Atalho"),
    ("Position", "Posição"),
    ("Items", "Itens"),
    ("Apps", "Apps"),
    ("Confidential copies", "Cópias confidenciais"),
    ("Network", "Rede"),
    ("Effects", "Efeitos"),
    ("Layout", "Layout"),
    ("From any app", "De qualquer app"),
    ("Back", "Voltar"),
    ("Next", "Avançar"),
    ("Bank card", "Cartão do banco"),
    ("Solid", "Opaco"),
    ("glass|Clear", "Transparente"),
    (
        "Sepia, Midnight, Forest and High contrast use their own colors.",
        "Sépia, Meia-noite, Floresta e Alto contraste usam cores próprias.",
    ),
    (
        "High contrast draws no effects.",
        "O alto contraste não desenha efeitos.",
    ),
    ("Icons in the sidebar", "Ícones na barra lateral"),
    ("Characters shown per item", "Caracteres mostrados por item"),
    (
        "Show icons for pinned and temporary items",
        "Mostrar ícones de itens fixados e temporários",
    ),
    (
        "Secrets always show with a lock and their name only.",
        "Os secrets sempre aparecem com um cadeado e só o nome.",
    ),
    ("Picture size", "Tamanho das imagens"),
    ("Add by name", "Adicionar pelo nome"),
    ("App name", "Nome do app"),
    (
        "How ClipCraft spots sensitive text",
        "Como o ClipCraft detecta texto sensível",
    ),
    ("Type the shortcut", "Digitar o atalho"),
    (
        "For combinations another app already uses: its key press never reaches ClipCraft.",
        "Para combinações que outro app já usa: quando você as pressiona, o ClipCraft não fica sabendo.",
    ),
    (
        "If the keys do nothing, another app already uses that combination: use the keyboard button to type the shortcut.",
        "Se as teclas não fizerem nada, outro app já usa essa combinação: use o botão do teclado para digitar o atalho.",
    ),
    ("Page {} of {}", "Página {} de {}"),
    ("Recently used", "Usados recentemente"),
    ("Your library right now", "Sua biblioteca agora"),
    ("Items in the history", "Itens no histórico"),
    ("Texts", "Textos"),
    ("Pictures", "Imagens"),
    ("Snippet folders", "Pastas de snippets"),
    ("Is everything working?", "Está tudo funcionando?"),
    ("More", "Mais"),
    ("Your privacy", "Sua privacidade"),
    (
        "Beyond a classic clipboard manager",
        "Além de um gerenciador clássico",
    ),
    ("Handy", "Úteis"),
    ("Credits", "Créditos"),
    (
        "Inspired by the open-source clipboard managers Clipy and Maccy. Built with Rust and egui. The look is the “Slate” design.",
        "Inspirado nos gerenciadores de área de transferência de código aberto Clipy e Maccy. Feito com Rust e egui. O visual é o design “Slate”.",
    ),
    // Slate P7
    ("Search {}", "Buscar em {}"),
    ("Clear filter", "Limpar o filtro"),
    ("{} + number pastes that row", "{} + número cola essa linha"),
    (
        "{} + number copies that row",
        "{} + número copia essa linha",
    ),
    ("All shortcuts…", "Todos os atalhos…"),
    ("Resume saving", "Retomar o salvamento"),
    // Slate P8
    (
        "The menu-bar icon is showing.",
        "O ícone da barra de menus está aparecendo.",
    ),
    (
        "The tray icon is showing.",
        "O ícone da bandeja está aparecendo.",
    ),
    (
        "The menu-bar icon is switched off.",
        "O ícone da barra de menus está desligado.",
    ),
    (
        "The tray icon is switched off.",
        "O ícone da bandeja está desligado.",
    ),
    (
        "The menu-bar icon isn't available here.",
        "O ícone da barra de menus não está disponível aqui.",
    ),
    (
        "The tray icon isn't available here.",
        "O ícone da bandeja não está disponível aqui.",
    ),
    (
        "Shortcuts for everything: hold ⌘ to see them",
        "Atalhos para tudo: segure ⌘ para ver",
    ),
    (
        "Shortcuts for everything: hold Ctrl to see them",
        "Atalhos para tudo: segure Ctrl para ver",
    ),
    ("Under the tray icon", "Embaixo do ícone da bandeja"),
    (
        "The value goes into your macOS Keychain; ClipCraft keeps only the name.",
        "O valor vai para o Keychain do macOS; o ClipCraft guarda só o nome.",
    ),
    (
        "The value goes into Windows Credential Manager; ClipCraft keeps only the name.",
        "O valor vai para o Gerenciador de Credenciais do Windows; o ClipCraft guarda só o nome.",
    ),
    (
        "The value goes into your system keyring (Secret Service); ClipCraft keeps only the name.",
        "O valor vai para o chaveiro do sistema (Secret Service); o ClipCraft guarda só o nome.",
    ),
    (
        "Use “Ignore next copy” in the tray menu before copying something you don't want saved.",
        "Use “Ignorar a próxima cópia” no menu da bandeja antes de copiar algo que você não quer salvar.",
    ),
    (
        "Hold ⌥ Option to delete it from the history",
        "Segure ⌥ Option para apagar do histórico",
    ),
    (
        "Hold Alt to delete it from the history",
        "Segure Alt para apagar do histórico",
    ),
    (
        "Works with Return and clicks in the window (Shift with a double-click).",
        "Funciona com Return e cliques na janela (Shift com clique duplo).",
    ),
    (
        "Use number keys as shortcuts (⌘ + number)",
        "Usar números como atalhos (⌘ + número)",
    ),
    (
        "Use number keys as shortcuts (Ctrl + number)",
        "Usar números como atalhos (Ctrl + número)",
    ),
    ("Picture width", "Largura da imagem"),
    ("Picture height", "Altura da imagem"),
    (
        "Hold ⌘ on any screen, in the pop-up or in a dialog:",
        "Segure ⌘ em qualquer tela, no pop-up ou num diálogo:",
    ),
    (
        "Hold Ctrl on any screen, in the pop-up or in a dialog:",
        "Segure Ctrl em qualquer tela, no pop-up ou num diálogo:",
    ),
    // Slate P9
    (
        "Nothing new: those snippets are already here.",
        "Nada novo: esses snippets já estão aqui.",
    ),
    ("Added to “{}”: {}.", "Adicionado a “{}”: {}."),
    ("Added {}.", "Adicionado: {}."),
    (
        "{} was already there and was skipped.",
        "{} já existia e foi ignorado.",
    ),
    (
        "{} were already there and were skipped.",
        "{} já existiam e foram ignorados.",
    ),
    (
        "{} shortcut was already in use and was left empty.",
        "{} atalho já estava em uso e ficou vazio.",
    ),
    (
        "{} shortcuts were already in use and were left empty.",
        "{} atalhos já estavam em uso e ficaram vazios.",
    ),
    // Shortcuts that came with an imported file, and import limits (security review)
    (
        "The file came with {} shortcut.",
        "O arquivo trazia {} atalho.",
    ),
    (
        "The file came with {} shortcuts.",
        "O arquivo trazia {} atalhos.",
    ),
    ("{} was turned on.", "{} foi ativado."),
    ("{} were turned on.", "{} foram ativados."),
    (
        "{} was left off: set it on the Snippets screen if you want it.",
        "{} ficou desativado: defina-o na tela Snippets se quiser.",
    ),
    (
        "{} were left off: set them on the Snippets screen if you want them.",
        "{} ficaram desativados: defina-os na tela Snippets se quiser.",
    ),
    (
        "{} wasn't allowed (a plain key or one the system uses, like copy or paste) and was removed.",
        "{} não era permitido (uma tecla sozinha ou uma que o sistema usa, como copiar ou colar) e foi removido.",
    ),
    (
        "{} weren't allowed (plain keys or ones the system uses, like copy or paste) and were removed.",
        "{} não eram permitidos (teclas sozinhas ou que o sistema usa, como copiar ou colar) e foram removidos.",
    ),
    (
        "Turn on the {} shortcut that came with this file?",
        "Ativar o atalho que veio com este arquivo ({})?",
    ),
    (
        "Turn on the {} shortcuts that came with this file?",
        "Ativar os {} atalhos que vieram com este arquivo?",
    ),
    (
        "They will work in every app. Turn them on only if you trust where the file came from (your own backup, for example).",
        "Eles vão funcionar em todos os apps. Ative-os só se você confia na origem do arquivo (o seu próprio backup, por exemplo).",
    ),
    ("and {} more", "e mais {}"),
    ("Keep them off", "Deixar desativados"),
    ("Turn them on", "Ativar"),
    (
        "{} needs ⌘, ⌃ or ⌥, or it would fire while typing",
        "{} precisa de ⌘, ⌃ ou ⌥, senão dispararia ao digitar",
    ),
    (
        "{} needs Ctrl, Alt or Win, or it would fire while typing",
        "{} precisa de Ctrl, Alt ou Win, senão dispararia ao digitar",
    ),
    (
        "{} is kept for the system and other apps (copy, paste, undo, switching apps)",
        "{} é reservado para o sistema e outros apps (copiar, colar, desfazer, trocar de app)",
    ),
    (
        "That file is too large to import ({} MB; the most is {} MB).",
        "Esse arquivo é grande demais para importar ({} MB; o máximo é {} MB).",
    ),
    (
        "The pictures in that file are too large to import together (the most is {} million pixels in all).",
        "As imagens desse arquivo são grandes demais para importar juntas (o máximo é {} milhões de pixels no total).",
    ),
    ("Using an item", "Usar um item"),
    (
        "The same everywhere: window, pop-up, menu-bar menu, and a folder's or snippet's own shortcut.",
        "Igual em todo lugar: janela, pop-up, menu da barra de menus e o atalho próprio de uma pasta ou snippet.",
    ),
    (
        "The same everywhere: window, pop-up, tray menu, and a folder's or snippet's own shortcut.",
        "Igual em todo lugar: janela, pop-up, menu da bandeja e o atalho próprio de uma pasta ou snippet.",
    ),
    (
        "⏎ · double-click · a click in the pop-up or the menu · ⌘1–9 · its own shortcut",
        "⏎ · clique duplo · um clique no pop-up ou no menu · ⌘1–9 · o atalho próprio",
    ),
    (
        "Enter · double-click · a click in the pop-up or the menu · Ctrl+1–9 · its own shortcut",
        "Enter · clique duplo · um clique no pop-up ou no menu · Ctrl+1–9 · o atalho próprio",
    ),
    (
        "Copies, and pastes if “Paste automatically” is on. The Paste button always pastes.",
        "Copia, e cola se “Colar automaticamente” estiver ligado. O botão Colar sempre cola.",
    ),
    (
        "⌘⏎ · the Copy only button · Copy only in the right-click menu",
        "⌘⏎ · o botão Apenas copiar · Apenas copiar no menu do botão direito",
    ),
    (
        "Ctrl+Enter · the Copy only button · Copy only in the right-click menu",
        "Ctrl+Enter · o botão Apenas copiar · Apenas copiar no menu do botão direito",
    ),
    ("Pick several items", "Escolher vários itens"),
    (
        "⇧-click · ⌘-click · ⇧↑ ⇧↓ · ⇧Space",
        "⇧-clique · ⌘-clique · ⇧↑ ⇧↓ · ⇧Espaço",
    ),
    (
        "Shift-click · Ctrl-click · Shift+↑ ↓ · Ctrl+Space (Shift+Space in the pop-up)",
        "Shift-clique · Ctrl-clique · Shift+↑ ↓ · Ctrl+Espaço (Shift+Espaço no pop-up)",
    ),
    (
        "Picks history items or snippets to paste together, in the order you pick them. Esc clears the picks.",
        "Escolhe itens do histórico ou snippets para colar juntos, na ordem em que você escolheu. Esc limpa a escolha.",
    ),
    ("Copies without pasting.", "Copia sem colar."),
    ("Open a folder", "Abrir uma pasta"),
    ("the folder's shortcut", "o atalho da pasta"),
    (
        "Opens what “Shortcut opens” says (pop-up or window), on that folder.",
        "Abre o que “O atalho abre” define (pop-up ou janela), já naquela pasta.",
    ),
    ("While choosing", "Ao escolher"),
    (
        "hold ⌥ Option · hold ⇧ Shift",
        "segure ⌥ Option · segure ⇧ Shift",
    ),
    ("hold Alt · hold Shift", "segure Alt · segure Shift"),
    (
        "In the window, the first deletes the item from the history; the second pastes it and then deletes it. Turn them on in Advanced.",
        "Na janela, o primeiro apaga o item do histórico; o segundo cola e depois apaga. Ligue-os em Avançado.",
    ),
    // Tours: the coach-mark card (docs/specs/tours.md §7.2) and the overlay's demo tour.
    ("Tour: {}, step {} of {}", "Tour: {}, passo {} de {}"),
    ("{} of {}", "{} de {}"),
    ("Step {} of {}", "Passo {} de {}"),
    ("Tour options", "Opções do tour"),
    ("Skip the tour", "Pular o tour"),
    ("Don't show tours again", "Não mostrar mais tours"),
    ("Skip this step", "Pular este passo"),
    ("Show me", "Mostre para mim"),
    ("Done", "Concluir"),
    ("Less", "Menos"),
    ("Done. {} {}", "Pronto. {} {}"),
    (
        "Press F6 to go to the tour.",
        "Pressione F6 para ir ao tour.",
    ),
    (
        "Practice mode · sample items",
        "Modo de prática · itens de exemplo",
    ),
    ("Try it: press", "Tente: pressione"),
    ("A look around", "Uma volta pelo app"),
    ("This is your history", "Este é o seu histórico"),
    (
        "Everything you copy shows up here, newest first.",
        "Tudo o que você copia aparece aqui, do mais novo para o mais antigo.",
    ),
    ("Keep what you reuse", "Guarde o que você reutiliza"),
    (
        "Pin an item to keep it at the top.",
        "Fixe um item para mantê-lo no topo.",
    ),
    ("Pinned. It stays at the top.", "Fixado. Ele fica no topo."),
    (
        "What you use less often waits here: save to Secrets, make temporary, add to Snippets.",
        "O que você usa menos fica aqui: salvar em Secrets, tornar temporário, adicionar aos Snippets.",
    ),
    (
        "“Keep pinned, clear the rest” removes everything except what you pinned.",
        "“Manter fixados, limpar o resto” remove tudo, menos o que você fixou.",
    ),
    ("Open it from anywhere", "Abra de qualquer lugar"),
    (
        "This shortcut opens ClipCraft from any app.",
        "Este atalho abre o ClipCraft em qualquer app.",
    ),
    ("The pop-up", "O pop-up"),
    (
        "Use ↑ ↓ and press ⏎, or click an item.",
        "Use ↑ ↓ e pressione ⏎, ou clique num item.",
    ),
    ("That's the tour", "Fim do tour"),
    (
        "Every part of ClipCraft will have a short tour like this one.",
        "Cada parte do ClipCraft vai ter um tour curto como este.",
    ),
    // The welcome tour (docs/specs/tours.md §7.3) and the welcome sheet's "Show me around"
    ("Show me around", "Mostre como funciona"),
    (
        "Everything you copy shows up here, newest first. For this tour you'll practise with sample items.",
        "Tudo o que você copia aparece aqui, do mais novo para o mais antigo. Neste tour você vai praticar com itens de exemplo.",
    ),
    ("Copy something", "Copie alguma coisa"),
    (
        "Switch to any app and copy a few words, as you always do. Then come back.",
        "Vá para qualquer app e copie algumas palavras, como sempre. Depois volte aqui.",
    ),
    (
        "Try it: copy some text in another app.",
        "Tente: copie um texto em outro app.",
    ),
    (
        "Got it. Your copy is at the top.",
        "Pronto. Sua cópia está no topo.",
    ),
    (
        "Got it. It was already in your history, so it moved to the top.",
        "Pronto. Já estava no seu histórico, então foi para o topo.",
    ),
    (
        "Saving is paused, so that copy wasn't saved.",
        "Salvar cópias está pausado, então essa não foi salva.",
    ),
    (
        "Resume saving, then copy some text again.",
        "Retome o salvamento e copie um texto de novo.",
    ),
    (
        "ClipCraft saw that copy but didn't save it, because {}.",
        "O ClipCraft viu essa cópia, mas não a salvou, porque {}.",
    ),
    (
        "it came from an app you excluded",
        "veio de um app que você excluiu",
    ),
    (
        "the app marked it as short-lived",
        "o app marcou como passageira",
    ),
    ("it came from another device", "veio de outro dispositivo"),
    (
        "Ignore next copy was on",
        "\"Ignorar a próxima cópia\" estava ligado",
    ),
    (
        "it matched one of your rules",
        "bateu com uma das suas regras",
    ),
    ("Try it: copy something else.", "Tente: copie outra coisa."),
    (
        "A few words you copied in another app",
        "Algumas palavras que você copiou em outro app",
    ),
    (
        "This shortcut opens ClipCraft from any app. It works here too.",
        "Este atalho abre o ClipCraft em qualquer app. Aqui também funciona.",
    ),
    (
        "That's the pop-up. It opens wherever you are.",
        "Esse é o pop-up. Ele abre onde você estiver.",
    ),
    (
        "That's it. It brings ClipCraft up wherever you are.",
        "É isso. Ele traz o ClipCraft onde você estiver.",
    ),
    (
        "Shortcuts can't be set up in this session, so use the window instead.",
        "Os atalhos não podem ser configurados nesta sessão, então use a janela.",
    ),
    (
        "Try it: click Show me to open the pop-up.",
        "Tente: clique em Mostre para mim para abrir o pop-up.",
    ),
    (
        "You haven't set a shortcut yet. Set one in Settings → Shortcuts.",
        "Você ainda não definiu um atalho. Defina um em Configurações → Atalhos.",
    ),
    ("Pick one", "Escolha um item"),
    (
        "Use ↑ ↓ and press ⏎, or click an item. Nothing is pasted while you practise.",
        "Use ↑ ↓ e pressione ⏎, ou clique num item. Nada é colado enquanto você pratica.",
    ),
    (
        "Done. Outside the tour, ClipCraft pastes it into the app you were in.",
        "Pronto. Fora do tour, o ClipCraft cola no app em que você estava.",
    ),
    (
        "Done. Outside the tour it's copied, and you press ⌘V. To let ClipCraft paste, allow it in Accessibility.",
        "Pronto. Fora do tour ele é copiado e você pressiona ⌘V. Para o ClipCraft colar, permita em Acessibilidade.",
    ),
    (
        "Done. Outside the tour it's copied, so you can paste it yourself.",
        "Pronto. Fora do tour ele é copiado, e você mesmo cola.",
    ),
    (
        "Try it: click the pin, or press",
        "Tente: clique no alfinete ou pressione",
    ),
    ("Help is always here", "A ajuda está sempre aqui"),
    (
        "Every part of ClipCraft has a short tour like this one. Find them here, or press ⌘?.",
        "Cada parte do ClipCraft tem um tour curto como este. Encontre todos aqui, ou pressione ⌘?.",
    ),
    (
        "Every part of ClipCraft has a short tour like this one. Find them here, or press F1.",
        "Cada parte do ClipCraft tem um tour curto como este. Encontre todos aqui, ou pressione F1.",
    ),
    (
        "Things you copied during the tour are in your history as usual.",
        "O que você copiou durante o tour está no seu histórico, como sempre.",
    ),
    ("See all tours", "Ver todos os tours"),
    // Tours: Settings → Help, the status bar's Help button and F1 / ⌘? (docs/specs/tours.md
    // §3.7, §5.7, §7.2)
    ("Help", "Ajuda"),
    ("Help and tours", "Ajuda e tours"),
    ("Help and tours (⌘?)", "Ajuda e tours (⌘?)"),
    ("Help and tours (F1)", "Ajuda e tours (F1)"),
    (
        "new tours, or one to finish",
        "tours novos, ou um para terminar",
    ),
    ("Tours", "Tours"),
    (
        "Offer tours when I open something new",
        "Oferecer tours quando eu abrir algo novo",
    ),
    (
        "Tour progress can't be saved right now.",
        "O progresso dos tours não pode ser salvo agora.",
    ),
    ("Start here", "Comece aqui"),
    ("Everyday", "No dia a dia"),
    ("Keep things safe", "Para ficar seguro"),
    ("Make it yours", "Do seu jeito"),
    ("Moving and maintenance", "Mudanças e manutenção"),
    ("about 1 minute", "cerca de 1 minuto"),
    ("30 s", "30 s"),
    ("1 min", "1 min"),
    ("{} step", "{} passo"),
    ("{} steps", "{} passos"),
    ("tour|Done", "Concluído"),
    ("Skipped", "Pulado"),
    ("tour|New", "Novo"),
    ("Updated", "Atualizado"),
    ("Start", "Começar"),
    ("Replay", "Rever"),
    ("Reset tour progress…", "Zerar o progresso dos tours…"),
    (
        "Mark every tour as not started?",
        "Marcar todos os tours como não iniciados?",
    ),
    ("Reset", "Zerar"),
    ("Other help", "Mais ajuda"),
    ("Release notes", "Notas da versão"),
    // Tours: contextual offers (docs/specs/tours.md §3.6, §7.2)
    ("New here?", "Primeira vez aqui?"),
    (
        "Take a 1-minute tour of {}.",
        "Faça um tour de 1 minuto por {}.",
    ),
    ("Start tour", "Começar o tour"),
    ("Not now", "Agora não"),
    ("Don't offer tours", "Não oferecer tours"),
    (
        "Tours are off. Find them in Settings → Help.",
        "Tours desligados. Eles estão em Configurações → Ajuda.",
    ),
    ("Tour offer: {}", "Oferta de tour: {}"),
    (
        "Finish the welcome tour?",
        "Terminar o tour de boas-vindas?",
    ),
    (
        "You left it at step {} of {}. The rest takes about a minute.",
        "Você parou no passo {} de {}. O resto leva cerca de um minuto.",
    ),
    ("Resume tour", "Retomar o tour"),
    ("Show me how it works", "Mostre como funciona"),
    ("What happened?", "O que aconteceu?"),
    // Tours batch A: popup, history, search, pins, temporary (docs/specs/tours.md §7.3)
    ("Type to find", "Digite para achar"),
    (
        "Just start typing. You don't need to click the search field.",
        "É só começar a digitar. Não precisa clicar no campo de busca.",
    ),
    ("Try it: type “meet”.", "Tente: digite “meet”."),
    (
        "Only matching items are left.",
        "Só sobraram os itens que combinam.",
    ),
    ("Snippets are one key away", "Os Snippets estão a uma tecla"),
    (
        "Press ⇥ to switch between History and Snippets.",
        "Pressione ⇥ para alternar entre o Histórico e os Snippets.",
    ),
    (
        "These are your Snippets. Press ⇥ to go back.",
        "Estes são os seus Snippets. Pressione ⇥ para voltar.",
    ),
    ("Open the pop-up", "Abra o pop-up"),
    ("Here it is.", "Aqui está."),
    (
        "Your shortcut opens the full window. You can change that in Settings → General.",
        "O seu atalho abre a janela inteira. Você pode mudar isso em Configurações → Geral.",
    ),
    (
        "Press the shortcut in any app. The pop-up opens where your pointer is.",
        "Pressione o atalho em qualquer app. O pop-up abre onde está o seu ponteiro.",
    ),
    (
        "⏎ copies it, so you can paste it yourself.",
        "⏎ copia, e você mesmo cola.",
    ),
    (
        "⏎ pastes into the app you were in. {} only copies it, so you can paste it yourself.",
        "⏎ cola no app em que você estava. {} apenas copia, e você mesmo cola.",
    ),
    ("Paste, or just copy", "Colar, ou apenas copiar"),
    (
        "Copied only (practice: nothing was copied).",
        "Apenas copiado (prática: nada foi copiado).",
    ),
    (
        "Done (practice: nothing was pasted).",
        "Pronto (prática: nada foi colado).",
    ),
    ("Use an item", "Use um item"),
    ("Choose an item", "Escolha um item"),
    (
        "Click an item, or move with ↑ ↓. Its details show on the right. Shift-click or ⌘-click (Ctrl-click) picks several to paste together.",
        "Clique num item, ou mova com ↑ ↓. Os detalhes aparecem à direita. Shift-clique ou ⌘-clique (Ctrl-clique) escolhe vários para colar juntos.",
    ),
    ("That's the detail panel.", "Esse é o painel de detalhes."),
    (
        "Press ⏎, double-click, or click Copy. ClipCraft copies it, so you can paste it yourself.",
        "Pressione ⏎, clique duas vezes, ou clique em Copiar. O ClipCraft copia, e você mesmo cola.",
    ),
    (
        "Press ⏎, double-click, or click Paste. ClipCraft steps aside and pastes it into the app you were in.",
        "Pressione ⏎, clique duas vezes, ou clique em Colar. O ClipCraft sai da frente e cola no app em que você estava.",
    ),
    ("Use it", "Use o item"),
    ("Quick numbers", "Números rápidos"),
    (
        "The first nine items have numbers. {} uses one straight away.",
        "Os nove primeiros itens têm números. {} usa um na hora.",
    ),
    ("Item 3, used.", "Item 3, usado."),
    (
        "Hold {} on any screen to see the keys for its buttons.",
        "Segure {} em qualquer tela para ver as teclas dos botões.",
    ),
    ("Every key, on screen", "Todas as teclas, na tela"),
    ("Search and filters", "Busca e filtros"),
    (
        "Type a few letters. The list keeps only what matches. The same key finds the search box on Snippets, Secrets and the pop-up.",
        "Digite algumas letras. A lista fica só com o que combina. A mesma tecla acha a busca em Snippets, Secrets e no pop-up.",
    ),
    (
        "Try it: press {} and type “order”.",
        "Tente: pressione {} e digite “order”.",
    ),
    ("Found it.", "Achou."),
    (
        "Letters in order work too",
        "Letras em ordem também funcionam",
    ),
    (
        "Smart search also finds “meeting” when you type “mtng”. You can change how search works in Settings → General.",
        "A busca inteligente também acha “meeting” quando você digita “mtng”. Você pode mudar como a busca funciona em Configurações → Geral.",
    ),
    ("Show one kind", "Mostre um tipo só"),
    (
        "Choose Pinned, Images or another kind to see only those items.",
        "Escolha Fixados, Imagens ou outro tipo para ver só esses itens.",
    ),
    (
        "Now you only see one kind. Choose All to see everything.",
        "Agora você só vê um tipo. Escolha Tudo para ver tudo.",
    ),
    ("Clear it", "Limpe a busca"),
    (
        "Press Esc, or click ×, to see everything again.",
        "Pressione Esc, ou clique em ×, para ver tudo de novo.",
    ),
    ("Back to the whole list.", "De volta à lista inteira."),
    ("Pin what you reuse", "Fixe o que você reutiliza"),
    (
        "Pick something you reuse",
        "Escolha algo que você reutiliza",
    ),
    ("Choose the meeting notes.", "Escolha as notas da reunião."),
    ("Selected.", "Selecionado."),
    ("Pin it", "Fixe o item"),
    (
        "Pinned items stay at the top, and Clear history can keep them.",
        "Itens fixados ficam no topo, e Limpar histórico pode mantê-los.",
    ),
    (
        "Pinned. It moved to the top.",
        "Fixado. Ele foi para o topo.",
    ),
    (
        "The Pinned list shows only pinned items. Press {} again to unpin. With a pin selected, F2 gives it a title, {} moves it, and {} edits its text.",
        "A lista Fixados mostra só os itens fixados. Pressione {} de novo para desafixar. Com um fixado selecionado, F2 dá um título, {} o move e {} edita o texto.",
    ),
    ("All your pins", "Todos os seus fixados"),
    (
        "These are your pinned items.",
        "Estes são os seus itens fixados.",
    ),
    (
        "Passwords that clean up after themselves",
        "Senhas que se apagam sozinhas",
    ),
    (
        "When you copy a card number, password or key, ClipCraft hides it and removes it after {} s. It's never saved to disk. Watch the sample password: it removes itself in a moment.",
        "Quando você copia um número de cartão, uma senha ou uma chave, o ClipCraft esconde e remove depois de {} s. Nunca é salvo no disco. Veja a senha de exemplo: ela se remove daqui a pouco.",
    ),
    ("Spotted and hidden", "Detectado e escondido"),
    ("Peek at it", "Dê uma espiada"),
    (
        "Show reveals it for a few seconds.",
        "Mostrar revela o item por alguns segundos.",
    ),
    (
        "Try it: click Show, or press",
        "Tente: clique em Mostrar ou pressione",
    ),
    (
        "It hides again by itself.",
        "Ele se esconde de novo sozinho.",
    ),
    ("Keep it after all", "Mantenha, afinal"),
    (
        "If it isn't secret, Keep makes it a normal item.",
        "Se não for segredo, Manter o torna um item normal.",
    ),
    (
        "Try it: click Keep, or press",
        "Tente: clique em Manter ou pressione",
    ),
    (
        "Kept. It won't remove itself now.",
        "Mantido. Agora ele não se remove mais.",
    ),
    ("You decide", "Você decide"),
    (
        "Choose the time, or turn spotting off, in Settings → Privacy & secrets.",
        "Escolha o tempo, ou desligue a detecção, em Configurações → Privacidade e secrets.",
    ),
    // Tours batch B (T8): secrets, snippets, delete, detail, pictures
    (
        "Keep secrets in your system's vault",
        "Guarde secrets no cofre do seu sistema",
    ),
    ("Save it under a name", "Guarde com um nome"),
    (
        "Save to Secrets moves an item into {}. Give it a name you'll recognise.",
        "Salvar em Secrets move um item para o {}. Dê um nome que você reconheça.",
    ),
    (
        "Try it: click Save to Secrets…, or press",
        "Tente: clique em Salvar em Secrets… ou pressione",
    ),
    (
        "Saved. History now shows only its name.",
        "Salvo. O histórico agora mostra só o nome.",
    ),
    ("Your secrets", "Os seus secrets"),
    (
        "All your secrets are listed here, by name.",
        "Todos os seus secrets ficam listados aqui, pelo nome.",
    ),
    (
        "Try it: click Secrets, or press",
        "Tente: clique em Secrets ou pressione",
    ),
    ("Here they are.", "Aqui estão."),
    ("See it only when you ask", "Veja só quando pedir"),
    (
        "The value stays hidden until you press Show. It hides again by itself.",
        "O valor fica escondido até você pressionar Mostrar. Ele se esconde de novo sozinho.",
    ),
    ("Shown for a moment.", "Mostrado por um instante."),
    ("Paste it safely", "Cole com segurança"),
    (
        "A pasted secret never enters your history.",
        "Um secret colado nunca entra no seu histórico.",
    ),
    ("One more thing", "Mais uma coisa"),
    (
        "The first time you save or use a real secret, macOS asks if ClipCraft may use your keychain. Choose Always Allow.",
        "Na primeira vez que você salvar ou usar um secret de verdade, o macOS pergunta se o ClipCraft pode usar o seu Keychain. Escolha Sempre Permitir.",
    ),
    (
        "Your secrets are kept in Windows Credential Manager. Nothing else is needed.",
        "Os seus secrets ficam no Gerenciador de Credenciais do Windows. Não é preciso mais nada.",
    ),
    (
        "The first time you save or use a real secret, your system may ask you to unlock your keyring.",
        "Na primeira vez que você salvar ou usar um secret de verdade, o sistema pode pedir para desbloquear o seu chaveiro.",
    ),
    (
        "Snippets for text you type again and again",
        "Snippets para o texto que você digita sempre",
    ),
    ("Make a folder", "Crie uma pasta"),
    (
        "Folders keep snippets in order. Each folder can have its own shortcut.",
        "Pastas mantêm os snippets organizados. Cada pasta pode ter o seu próprio atalho.",
    ),
    ("New folder made.", "Pasta nova criada."),
    ("Add a snippet", "Adicione um snippet"),
    (
        "Give it a title and type the text you reuse. Drag a row to put it where you want it.",
        "Dê um título e digite o texto que você reutiliza. Arraste uma linha para pô-la onde quiser.",
    ),
    (
        "Try it: click New snippet, or press",
        "Tente: clique em Novo snippet ou pressione",
    ),
    (
        "Saved. Snippets save as you type.",
        "Salvo. Os snippets se salvam enquanto você digita.",
    ),
    ("Fill in the date for you", "A data preenchida para você"),
    (
        "Insert {date}, {time} or {clipboard}. They're filled in each time you paste.",
        "Insira {date}, {time} ou {clipboard}. Eles são preenchidos cada vez que você cola.",
    ),
    ("Try it: click {date}.", "Tente: clique em {date}."),
    (
        "It's filled in when you paste.",
        "É preenchido quando você cola.",
    ),
    ("Paste it by shortcut", "Cole por atalho"),
    (
        "Record a shortcut here to paste this snippet from any app. To paste several at once, Shift-click or ⌘-click (Ctrl-click) their rows and press Enter.",
        "Defina um atalho aqui para colar este snippet de qualquer app. Para colar vários de uma vez, clique nas linhas com Shift ou ⌘ (Ctrl) e aperte Enter.",
    ),
    ("Snippets from anywhere", "Snippets de qualquer lugar"),
    (
        "You haven't set a Snippets shortcut yet. Set one in Settings → Shortcuts.",
        "Você ainda não definiu um atalho para Snippets. Defina um em Configurações → Atalhos.",
    ),
    (
        "Your snippets, ready to paste.",
        "Os seus snippets, prontos para colar.",
    ),
    (
        "Your Snippets shortcut opens them from any app.",
        "O seu atalho de Snippets abre os snippets de qualquer app.",
    ),
    (
        "Your Snippets shortcut opens the pop-up on them, from any app.",
        "O seu atalho de Snippets abre o pop-up neles, de qualquer app.",
    ),
    ("Delete, undo and clear", "Apagar, desfazer e limpar"),
    ("Delete one", "Apague um item"),
    (
        "Something in your history that shouldn't be there? Delete it. To delete several, Shift-click or ⌘-click (Ctrl-click) them first: one Undo brings them all back.",
        "Tem algo no seu histórico que não devia estar lá? Apague. Para apagar vários, Shift-clique ou ⌘-clique (Ctrl-clique) neles antes: um Desfazer traz todos de volta.",
    ),
    (
        "Try it: click the bin, or press",
        "Tente: clique na lixeira ou pressione",
    ),
    (
        "Deleted. It's gone from the list.",
        "Apagado. Saiu da lista.",
    ),
    ("Changed your mind?", "Mudou de ideia?"),
    (
        "Undo brings it back. While this step shows, it waits for you.",
        "Desfazer traz de volta. Enquanto este passo aparece, ele espera por você.",
    ),
    (
        "Try it: click Undo, or press",
        "Tente: clique em Desfazer ou pressione",
    ),
    (
        "Restored. It's back where it was.",
        "Restaurado. Voltou para onde estava.",
    ),
    (
        "Clear history removes many items at once. You can keep pinned ones.",
        "Limpar histórico remove muitos itens de uma vez. Você pode manter os fixados.",
    ),
    (
        "Cleared. Your pinned items stayed.",
        "Limpo. Os seus itens fixados ficaram.",
    ),
    (
        "Cleared. Here only the sample items went.",
        "Limpo. Aqui só saíram os itens de exemplo.",
    ),
    (
        "This is Clear history. Choose what to clear, or Cancel.",
        "Este é o Limpar histórico. Escolha o que limpar, ou Cancelar.",
    ),
    ("Clear on a schedule", "Limpe com hora marcada"),
    (
        "Settings → General can clear history when you quit, or every day or week.",
        "Configurações → Geral pode limpar o histórico quando você sai, ou todo dia ou toda semana.",
    ),
    ("Everything about an item", "Tudo sobre um item"),
    ("Everything about it", "Tudo sobre ele"),
    (
        "See when you copied it, how often you used it, and where it came from.",
        "Veja quando você copiou, quantas vezes usou e de onde veio.",
    ),
    (
        "More has Save to Secrets, Make temporary, Add to snippets and Show as code.",
        "Em Mais estão Salvar em Secrets, Tornar temporário, Adicionar aos snippets e Mostrar como código.",
    ),
    (
        "Try it: click ···, or move to it with Tab and press Space.",
        "Tente: clique em ···, ou chegue nele com Tab e pressione Espaço.",
    ),
    (
        "Everything else you can do with it. Esc closes the menu.",
        "Tudo o mais que você pode fazer com ele. Esc fecha o menu.",
    ),
    ("Show code as code", "Mostre código como código"),
    (
        "Code gets colours and a Format button.",
        "Código ganha cores e um botão Formatar.",
    ),
    (
        "Try it: press {}, or choose More actions → Show as code.",
        "Tente: pressione {}, ou escolha Mais ações → Mostrar como código.",
    ),
    (
        "Coloured. The Language menu changes how it is read.",
        "Colorido. O menu Linguagem muda como ele é lido.",
    ),
    ("Tidy it up", "Deixe arrumado"),
    (
        "Format lines it up neatly.",
        "Formatar alinha tudo direitinho.",
    ),
    (
        "Done. Format tidies it whenever the lines get messy.",
        "Pronto. Formatar arruma sempre que as linhas ficarem bagunçadas.",
    ),
    ("Pictures too", "Imagens também"),
    (
        "Copied pictures show up with a preview.",
        "Imagens copiadas aparecem com uma prévia.",
    ),
    ("Name it", "Dê um nome"),
    (
        "Give a picture a name to find it later.",
        "Dê um nome à imagem para achá-la depois.",
    ),
    (
        "Try it: click Name and type a name.",
        "Tente: clique em Nome e digite um nome.",
    ),
    (
        "Named. It shows under that name now.",
        "Nomeada. Agora ela aparece com esse nome.",
    ),
    ("Sample picture", "Imagem de exemplo"),
    ("Only pictures", "Só imagens"),
    (
        "Choose Images to see just pictures.",
        "Escolha Imagens para ver só imagens.",
    ),
    ("These are your pictures.", "Estas são as suas imagens."),
    // Tours batch C (T9, docs/specs/tours.md §7.4): the Real tours and the put-back card.
    ("Keep them", "Manter"),
    ("Put back what I had", "Voltar ao que eu tinha"),
    (
        "You changed {} setting during this tour.",
        "Você mudou {} configuração durante este tour.",
    ),
    (
        "You changed {} settings during this tour.",
        "Você mudou {} configurações durante este tour.",
    ),
    (
        "That's where it is. Nothing was changed.",
        "É aqui que fica. Nada foi mudado.",
    ),
    ("Decide what is saved", "Decida o que é salvo"),
    (
        "Turn this off and ClipCraft stops saving copies until you turn it on again.",
        "Desligue isto e o ClipCraft para de salvar cópias até você ligar de novo.",
    ),
    (
        "Try it: click Saving copies, or press",
        "Tente: clique em Salvando cópias ou pressione",
    ),
    (
        "That's the switch. Nothing was changed.",
        "Esse é o botão. Nada foi mudado.",
    ),
    (
        "Saving again. New copies are saved.",
        "Salvando de novo. Cópias novas são salvas.",
    ),
    ("Skip just one", "Pule só uma"),
    (
        "The menu-bar menu has Ignore next copy, for one private copy.",
        "O menu da barra de menus tem Ignorar a próxima cópia, para uma cópia particular.",
    ),
    (
        "The tray menu has Ignore next copy, for one private copy.",
        "O menu da bandeja tem Ignorar a próxima cópia, para uma cópia particular.",
    ),
    ("Never from these apps", "Nunca destes apps"),
    (
        "List apps whose copies ClipCraft should ignore.",
        "Liste os apps cujas cópias o ClipCraft deve ignorar.",
    ),
    (
        "Text you never want saved",
        "Texto que você nunca quer salvo",
    ),
    (
        "Skip one-time codes, long numbers or your own patterns.",
        "Pule códigos de uso único, números longos ou os seus próprios padrões.",
    ),
    ("Make it look right", "Deixe com a sua cara"),
    ("Pick a theme", "Escolha um tema"),
    (
        "Seven looks, including High contrast. The preview changes as you choose.",
        "Sete visuais, incluindo Alto contraste. A prévia muda enquanto você escolhe.",
    ),
    ("Try it: click a theme.", "Tente: clique num tema."),
    ("That's your new look.", "Esse é o seu novo visual."),
    ("Pick an accent", "Escolha uma cor de destaque"),
    (
        "The accent colors buttons and selection. Some themes bring their own.",
        "A cor de destaque pinta botões e seleção. Alguns temas trazem a sua própria.",
    ),
    ("Try it: click a color.", "Tente: clique numa cor."),
    (
        "Done. Buttons and selection use it now.",
        "Pronto. Botões e seleção usam essa cor agora.",
    ),
    ("Your language", "O seu idioma"),
    (
        "English, Português, or match your system.",
        "English, Português, ou o mesmo do sistema.",
    ),
    ("Bigger or calmer", "Maior ou mais calmo"),
    (
        "Interface size makes everything larger. Reduce motion keeps things still.",
        "Tamanho da interface deixa tudo maior. Reduzir movimento deixa tudo parado.",
    ),
    ("Reduce motion", "Reduzir movimento"),
    ("Keys and shortcuts", "Teclas e atalhos"),
    ("Hold to see keys", "Segure para ver as teclas"),
    (
        "Hold {} on any screen. Every button shows its key.",
        "Segure {} em qualquer tela. Cada botão mostra a sua tecla.",
    ),
    ("Try it: hold", "Tente: segure"),
    (
        "Hold it any time, and the keys show on the buttons.",
        "Segure quando quiser, e as teclas aparecem nos botões.",
    ),
    (
        "Those are the keys. Let go to hide them.",
        "Essas são as teclas. Solte para escondê-las.",
    ),
    ("Keep them on screen", "Deixe na tela"),
    (
        "This button keeps the list of keys open.",
        "Este botão deixa a lista de teclas aberta.",
    ),
    (
        "Try it: click the keyboard button.",
        "Tente: clique no botão do teclado.",
    ),
    (
        "The list stays open until you click it again.",
        "A lista fica aberta até você clicar de novo.",
    ),
    ("Change any shortcut", "Mude qualquer atalho"),
    (
        "Click a shortcut, then press the keys you want.",
        "Clique num atalho e pressione as teclas que você quer.",
    ),
    ("None", "Nenhum"),
    ("Make the pop-up yours", "Deixe o pop-up do seu jeito"),
    ("Where it opens", "Onde ele abre"),
    (
        "At the pointer, under the menu-bar icon, in the middle, or where you left it.",
        "No ponteiro, embaixo do ícone da barra de menus, no meio, ou onde você deixou.",
    ),
    (
        "At the pointer, under the tray icon, in the middle, or where you left it.",
        "No ponteiro, embaixo do ícone da bandeja, no meio, ou onde você deixou.",
    ),
    ("What it shows", "O que ele mostra"),
    (
        "Turn the preview, search field, icons and footer on or off.",
        "Ligue ou desligue a prévia, o campo de busca, os ícones e o rodapé.",
    ),
    ("Pop-up or window", "Pop-up ou janela"),
    (
        "Your shortcut can open the full window instead, in Settings → General.",
        "O seu atalho pode abrir a janela inteira em vez disso, em Configurações → Geral.",
    ),
    ("Search field", "Campo de busca"),
    ("Footer", "Rodapé"),
    ("App icons", "Ícones dos apps"),
    ("{} px", "{} px"),
    ("Closing, the icon and quitting", "Fechar, o ícone e sair"),
    ("Close it, it keeps going", "Feche, ele continua"),
    (
        "Close this window. ClipCraft keeps saving in the menu bar.",
        "Feche esta janela. O ClipCraft continua salvando na barra de menus.",
    ),
    (
        "Close this window. ClipCraft keeps saving in the tray.",
        "Feche esta janela. O ClipCraft continua salvando na bandeja.",
    ),
    ("Try it: close this window.", "Tente: feche esta janela."),
    (
        "Close it any time: ClipCraft keeps running.",
        "Feche quando quiser: o ClipCraft continua aberto.",
    ),
    (
        "Closed, and ClipCraft kept running.",
        "Fechada, e o ClipCraft continuou aberto.",
    ),
    ("Bring it back", "Traga de volta"),
    (
        "Click the ClipCraft icon in the menu bar, or press your shortcut.",
        "Clique no ícone do ClipCraft na barra de menus ou pressione o seu atalho.",
    ),
    (
        "Click the ClipCraft icon in the tray, or press your shortcut.",
        "Clique no ícone do ClipCraft na bandeja ou pressione o seu atalho.",
    ),
    (
        "Click the ClipCraft icon in the menu bar.",
        "Clique no ícone do ClipCraft na barra de menus.",
    ),
    (
        "Click the ClipCraft icon in the tray.",
        "Clique no ícone do ClipCraft na bandeja.",
    ),
    (
        "Press your shortcut to bring it back.",
        "Pressione o seu atalho para trazê-lo de volta.",
    ),
    (
        "Any of these brings the window back.",
        "Qualquer um desses traz a janela de volta.",
    ),
    ("Welcome back.", "Bem-vindo de volta."),
    ("Quit for real", "Sair de verdade"),
    (
        "Choose Quit ClipCraft in the menu-bar menu, or press {} Q in this window.",
        "Escolha Sair do ClipCraft no menu da barra de menus ou pressione {} Q nesta janela.",
    ),
    (
        "Choose Quit ClipCraft in the tray menu, or press {} Q in this window.",
        "Escolha Sair do ClipCraft no menu da bandeja ou pressione {} Q nesta janela.",
    ),
    (
        "Closing this window quits ClipCraft now: keep running is off in Settings → General.",
        "Fechar esta janela sai do ClipCraft agora: continuar aberto está desligado em Configurações → Geral.",
    ),
    (
        "Bring things in, take them out",
        "Traga coisas, leve coisas",
    ),
    ("Bring snippets in", "Traga snippets"),
    (
        "Import a ClipCraft or Clipy snippets file from a folder's ··· menu.",
        "Importe um arquivo de snippets do ClipCraft ou do Clipy pelo menu ··· de uma pasta.",
    ),
    ("Take them with you", "Leve com você"),
    (
        "Export, in the same menu, saves your snippets to a file.",
        "Exportar, no mesmo menu, salva os seus snippets num arquivo.",
    ),
    ("Your history, as a file", "O seu histórico, num arquivo"),
    (
        "Settings → Privacy & secrets → Export history saves it as a file.",
        "Configurações → Privacidade e secrets → Exportar histórico salva ele num arquivo.",
    ),
    ("A copy before a reset", "Uma cópia antes de restaurar"),
    (
        "Restore factory settings offers Save a backup first.",
        "Restaurar padrões de fábrica oferece Salvar um backup antes.",
    ),
    ("New versions", "Versões novas"),
    (
        "ClipCraft checks once a day and shows a dot here when there's one.",
        "O ClipCraft verifica uma vez por dia e mostra um ponto aqui quando há uma.",
    ),
    ("Your choice", "Você escolhe"),
    (
        "Turn the check off in Settings → Privacy & secrets.",
        "Desligue a verificação em Configurações → Privacidade e secrets.",
    ),
    ("When something doesn't work", "Quando algo não funciona"),
    (
        "This list checks saving, pasting, the menu-bar icon, shortcuts and the vault.",
        "Esta lista verifica o salvamento, o colar, o ícone da barra de menus, os atalhos e o cofre.",
    ),
    (
        "This list checks saving, pasting, the tray icon, shortcuts and the vault.",
        "Esta lista verifica o salvamento, o colar, o ícone da bandeja, os atalhos e o cofre.",
    ),
    ("Fix it", "Conserte"),
    (
        "Each problem has a button that takes you to the fix.",
        "Cada problema tem um botão que leva você até a solução.",
    ),
    (
        "Paste these in a bug report. They have no personal data.",
        "Cole isso num relato de problema. Não há dados pessoais.",
    ),
    (
        "Start over, a little or a lot",
        "Recomece, um pouco ou muito",
    ),
    (
        "Choose to reset settings only, or more.",
        "Escolha restaurar só as configurações, ou mais.",
    ),
    ("Keep a copy first", "Guarde uma cópia antes"),
    (
        "Save a backup first lets you bring things back later.",
        "Salvar um backup antes deixa você trazer tudo de volta depois.",
    ),
    ("Everything means everything", "Tudo quer dizer tudo"),
    (
        "To erase everything, you type RESET. It can't be undone.",
        "Para apagar tudo, você digita RESET. Não dá para desfazer.",
    ),
    (
        "When the history can't be read",
        "Quando o histórico não pode ser lido",
    ),
    (
        "Your history couldn't be read",
        "O seu histórico não pôde ser lido",
    ),
    (
        "The file is damaged, locked, or from a newer ClipCraft. ClipCraft didn't change it.",
        "O arquivo está danificado, bloqueado, ou é de um ClipCraft mais novo. O ClipCraft não mexeu nele.",
    ),
    ("What still works", "O que continua funcionando"),
    (
        "Everything works, but new copies are kept only until you quit.",
        "Tudo funciona, mas cópias novas ficam só até você sair.",
    ),
    ("Start fresh", "Recomeçar"),
    (
        "Start fresh renames the old file and starts a new history with what you copied today. Nothing is deleted.",
        "Recomeçar renomeia o arquivo antigo e começa um histórico novo com o que você copiou hoje. Nada é apagado.",
    ),
    ("Getting it back", "Para voltar atrás"),
    (
        "To go back, rename the old file. The README explains how.",
        "Para voltar atrás, renomeie o arquivo antigo. O README explica como.",
    ),
    ("What gets saved", "O que é salvo"),
    ("What's saved", "O que é salvo"),
    (
        "Choose whether text and pictures are saved.",
        "Escolha se textos e imagens são salvos.",
    ),
    ("Copies marked private", "Cópias marcadas como particulares"),
    (
        "Password managers mark some copies as confidential. Choose what ClipCraft does with them.",
        "Gerenciadores de senhas marcam algumas cópias como confidenciais. Escolha o que o ClipCraft faz com elas.",
    ),
    ("Spot code", "Reconhecer código"),
    (
        "Turn this on, and text that looks like code gets colors and a Format button.",
        "Ligue isto, e texto que parece código ganha cores e um botão Formatar.",
    ),
    ("Try it: tick the box.", "Tente: marque a caixa."),
    (
        "Changed. It applies to what you copy from now on.",
        "Mudado. Vale para o que você copiar daqui em diante.",
    ),
    ("Save text", "Salvar texto"),
    ("Save pictures", "Salvar imagens"),
    ("Copies from other devices", "Cópias de outros dispositivos"),
    ("Not saved", "Não salvas"),
    ("Format automatically", "Formatar automaticamente"),
    ("Order and duplicates", "Ordem e repetidos"),
    ("What comes first", "O que vem primeiro"),
    (
        "Sort by last used, time copied, or most used.",
        "Ordene pelo último uso, pela hora da cópia ou pelos mais usados.",
    ),
    ("Try it: pick another order.", "Tente: escolha outra ordem."),
    (
        "Changed. The list follows it now.",
        "Mudado. A lista segue essa ordem agora.",
    ),
    (
        "Copy something twice, and ClipCraft moves it to the top instead of saving it twice.",
        "Copie algo duas vezes, e o ClipCraft leva para o topo em vez de salvar duas vezes.",
    ),
    ("Save it again", "Salvar de novo"),
    ("The menu-bar menu", "O menu da barra de menus"),
    ("The tray menu", "O menu da bandeja"),
    ("The icon", "O ícone"),
    (
        "Show or hide the menu-bar icon, and pick its look.",
        "Mostre ou esconda o ícone da barra de menus, e escolha o visual dele.",
    ),
    (
        "Show or hide the tray icon, and pick its look.",
        "Mostre ou esconda o ícone da bandeja, e escolha o visual dele.",
    ),
    ("How much it shows", "Quanto ele mostra"),
    (
        "Choose how many items show at the top, and how many per folder.",
        "Escolha quantos itens aparecem no topo, e quantos por pasta.",
    ),
    ("Snippets in the menu", "Snippets no menu"),
    (
        "Show your snippet folders, above or below the history.",
        "Mostre as suas pastas de snippets, acima ou abaixo do histórico.",
    ),
    ("Number keys as shortcuts", "Teclas numéricas como atalhos"),
    ("Clear history in the menu", "Limpar histórico no menu"),
    ("Pictures in the menu", "Imagens no menu"),
    // Several snippets at once (#248)
    ("{} snippets deleted", "{} snippets apagados"),
    ("{} snippets restored", "{} snippets restaurados"),
    (
        "Pictures can't be pasted together with text.",
        "Imagens não podem ser coladas junto com texto.",
    ),
    (
        "{} picture left out: pictures can't be joined with text.",
        "{} imagem ficou de fora: imagens não podem ser juntadas com texto.",
    ),
    ("{} selected", "{} selecionados"),
    ("Selection cleared", "Seleção limpa"),
    ("{}, {} of {} selected", "{}, {} de {} selecionados"),
    ("{} snippets selected", "{} snippets selecionados"),
    ("Delete snippets", "Apagar snippets"),
    (
        "Delete these {} snippets? You can undo it for a few seconds.",
        "Apagar estes {} snippets? Dá para desfazer por alguns segundos.",
    ),
    ("Clear selection", "Limpar seleção"),
    (
        "Pasted in this order, one after another. Between them: {}. Change it in Settings.",
        "Colados nesta ordem, um depois do outro. Entre eles: {}. Mude em Configurações.",
    ),
    ("New line", "Nova linha"),
    ("Blank line", "Linha em branco"),
    (
        "Between items pasted together",
        "Entre itens colados juntos",
    ),
    (
        "When you pick several history items or snippets with Shift-click or ⌘-click (Ctrl-click), they are pasted in the order you picked them, with this between them.",
        "Ao escolher vários itens do histórico ou snippets com Shift-clique ou ⌘-clique (Ctrl-clique), eles são colados na ordem em que você os escolheu, com isto entre eles.",
    ),
    ("Select a range", "Selecionar um intervalo"),
    ("Move, keeping the selection", "Mover, mantendo a seleção"),
    (
        "Add or remove from the selection",
        "Incluir ou tirar da seleção",
    ),
    ("Clear the selection", "Limpar a seleção"),
    ("Select several items", "Selecionar vários itens"),
    // Several History items at once (#223)
    ("{} items deleted", "{} itens apagados"),
    ("{} items restored", "{} itens restaurados"),
    ("{} items selected", "{} itens selecionados"),
    ("{} picture", "{} imagem"),
    ("{} pictures", "{} imagens"),
    (
        "Left out: {}. Pictures and secrets can't be joined into text.",
        "Ficaram de fora: {}. Imagens e secrets não podem ser juntados em texto.",
    ),
    (
        "Left out when pasted together: {}. Pictures and secrets can't be joined into text.",
        "Ficam de fora ao colar juntos: {}. Imagens e secrets não podem ser juntados em texto.",
    ),
    (
        "Nothing to paste together: pictures and secrets can't be joined into text.",
        "Nada para colar junto: imagens e secrets não podem ser juntados em texto.",
    ),
    ("{} item made temporary", "{} item tornado temporário"),
    ("{} items made temporary", "{} itens tornados temporários"),
    ("{} item kept", "{} item mantido"),
    ("{} items kept", "{} itens mantidos"),
    (
        "{} item left out: pictures and secrets can't be temporary.",
        "{} item ficou de fora: imagens e secrets não podem ser temporários.",
    ),
    (
        "{} items left out: pictures and secrets can't be temporary.",
        "{} itens ficaram de fora: imagens e secrets não podem ser temporários.",
    ),
    ("{} snippet added to “{}”", "{} snippet adicionado a “{}”"),
    (
        "{} snippets added to “{}”",
        "{} snippets adicionados a “{}”",
    ),
    (
        "{} item left out: temporary items and secrets can't be snippets.",
        "{} item ficou de fora: itens temporários e secrets não podem virar snippets.",
    ),
    (
        "{} items left out: temporary items and secrets can't be snippets.",
        "{} itens ficaram de fora: itens temporários e secrets não podem virar snippets.",
    ),
    ("Keep them (not temporary)", "Mantê-los (não temporários)"),
    ("Nothing changed", "Nada mudou"),
    // Pins you can name, edit and order (#228)
    ("Title of a pin", "Título de um fixado"),
    (
        "Move the pin up or down",
        "Mover o fixado para cima ou para baixo",
    ),
    ("Edit text…", "Editar texto…"),
    ("Edit text", "Editar texto"),
    ("Pinned items", "Itens fixados"),
    ("At the top", "No topo"),
    ("Folded into one line", "Recolhidos em uma linha"),
    (
        "Folded: History shows one line, “Pinned (7) ▸”, that opens them. A search always shows them.",
        "Recolhidos: o Histórico mostra uma linha, “Fixados (7) ▸”, que os abre. Uma busca sempre os mostra.",
    ),
    ("Pinned ({})", "Fixados ({})"),
    ("Moved {} pins", "{} fixados movidos"),
    ("Text changed", "Texto alterado"),
    (
        "Text changed. It looks private, so it is now temporary.",
        "Texto alterado. Parece privado, então agora é temporário.",
    ),
    (
        "Clear the search and show All or Pinned to reorder pins",
        "Limpe a busca e mostre Tudo ou Fixados para reordenar os fixados",
    ),
    (
        "Only pinned items can be moved. Pin it first.",
        "Só itens fixados podem ser movidos. Fixe-o primeiro.",
    ),
    (
        "Show the text first to edit it.",
        "Mostre o texto primeiro para editá-lo.",
    ),
    (
        "Pin it first to give it a title.",
        "Fixe-o primeiro para dar um título.",
    ),
    (
        "Change the text of this item. It is checked like text you copy: if it looks like a password or a key, the item becomes temporary.",
        "Mude o texto deste item. Ele é verificado como o texto que você copia: se parecer uma senha ou uma chave, o item fica temporário.",
    ),
    (
        "Save with ⌘⏎. Undo brings the old text back for a few seconds.",
        "Salve com ⌘⏎. Desfazer traz o texto antigo de volta por alguns segundos.",
    ),
    (
        "Save with Ctrl+Enter. Undo brings the old text back for a few seconds.",
        "Salve com Ctrl+Enter. Desfazer traz o texto antigo de volta por alguns segundos.",
    ),
    (
        "The text can't be empty. Delete the item instead.",
        "O texto não pode ficar vazio. Apague o item.",
    ),
    (
        "That is the value of a saved secret. It can't be kept as plain text in History.",
        "Esse é o valor de um secret salvo. Ele não pode ficar como texto simples no Histórico.",
    ),
    (
        "That looks like a password or a key, and Settings → Privacy & secrets says not to keep those.",
        "Isso parece uma senha ou uma chave, e Configurações → Privacidade e secrets manda não guardar esses.",
    ),
    ("A name for this pin", "Um nome para este fixado"),
    (
        "A pin is light: a title, a place in the list, and its text. For a shortcut or placeholders, use Snippets.",
        "Um fixado é simples: um título, um lugar na lista e o texto. Para atalho ou marcadores, use Snippets.",
    ),
    (
        "Change the text. Undo brings the old text back.",
        "Muda o texto. Desfazer traz o texto antigo de volta.",
    ),
    // Moving snippets (#249)
    (
        "Open a folder and clear the search to reorder",
        "Abra uma pasta e limpe a busca para reordenar",
    ),
    (
        "Can be moved: drag it, or press Option+Up or Option+Down",
        "Pode ser movido: arraste, ou aperte Option+↑ ou Option+↓",
    ),
    (
        "Can be moved: drag it, or press Alt+Up or Alt+Down",
        "Pode ser movido: arraste, ou aperte Alt+↑ ou Alt+↓",
    ),
    ("Move up", "Mover para cima"),
    ("Move down", "Mover para baixo"),
    ("Move to top", "Mover para o início"),
    ("Move to bottom", "Mover para o fim"),
    ("Move to folder", "Mover para a pasta"),
    ("Moved {} snippets", "{} snippets movidos"),
    ("Moved “{}”", "“{}” movido"),
    (
        "Moved to position {} of {}",
        "Movido para a posição {} de {}",
    ),
    ("Moved to folder {}", "Movido para a pasta {}"),
    (
        "Move the snippet up or down",
        "Mover o snippet para cima ou para baixo",
    ),
    // Colors (#219)
    ("Copy as {}", "Copiar como {}"),
    ("Copied as {}", "Copiado como {}"),
    ("Paste as", "Colar como"),
    // Text transforms on paste (#224)
    ("Paste as…", "Colar como…"),
    ("Trimmed", "Sem espaços nas pontas"),
    ("One line", "Em uma linha"),
    ("lower case", "minúsculas"),
    ("UPPER CASE", "MAIÚSCULAS"),
    ("Title Case", "Iniciais Maiúsculas"),
    ("Without empty lines", "Sem linhas vazias"),
    ("Quoted", "Citado"),
    (
        "Press the letter, or ⏎ for the first one. The item itself stays as it is.",
        "Aperte a letra, ou ⏎ para a primeira. O item em si não muda.",
    ),
    (
        "Only text can be pasted as another text: not pictures, secrets or hidden items.",
        "Só texto pode ser colado de outro jeito: imagens, segredos e itens ocultos não.",
    ),
    (
        "Paste them together, changed: trimmed, one line, case, quoted…",
        "Cole todos juntos, mudados: sem espaços nas pontas, em uma linha, maiúsculas ou minúsculas, citado…",
    ),
    (
        "Paste it changed: trimmed, one line, case, quoted…",
        "Cole mudado: sem espaços nas pontas, em uma linha, maiúsculas ou minúsculas, citado…",
    ),
    (
        "Copy color as HEX, RGB, HSL",
        "Copiar a cor como HEX, RGB, HSL",
    ),
    ("Colors", "Cores"),
    (
        "A text that is only a color code, like #4078FF, rgb(64, 120, 255) or hsl(222, 100%, 63%), gets a swatch and can be copied as HEX, RGB or HSL.",
        "Um texto que é só um código de cor, como #4078FF, rgb(64, 120, 255) ou hsl(222, 100%, 63%), ganha uma amostra e pode ser copiado como HEX, RGB ou HSL.",
    ),
    (
        "Also read hex codes without the # (like 4078ff)",
        "Reconhecer também códigos hex sem o # (como 4078ff)",
    ),
    (
        "Off by default: some words, like “facade”, are also valid hex codes.",
        "Desligado por padrão: algumas palavras, como “facade”, também são códigos hex válidos.",
    ),
    (
        "Also read color names (like red or tan)",
        "Reconhecer também nomes de cores (como red ou tan)",
    ),
    (
        "Off by default: a single word like “tan” is mostly just a word.",
        "Desligado por padrão: uma palavra solta como “tan” quase sempre é só uma palavra.",
    ),
    // Backup, restore and import from other apps (#217)
    (
        "The backup was written but couldn't be read back, so it was removed.",
        "O backup foi gravado, mas não pôde ser lido de volta, então foi removido.",
    ),
    (
        "There is no folder to save the backup in.",
        "Não há pasta para salvar o backup.",
    ),
    (
        "History: nothing new to add.",
        "Histórico: nada de novo para adicionar.",
    ),
    (
        "History: {} to add, {} of them pinned.",
        "Histórico: {} para adicionar, {} deles fixados.",
    ),
    ("History: {} to add.", "Histórico: {} para adicionar."),
    (
        "{} already in your history: left as they are.",
        "{} já estão no seu histórico: ficam como estão.",
    ),
    (
        "{} looks like a password or key: it will be kept hidden and temporary.",
        "{} parece uma senha ou chave: ficará oculto e temporário.",
    ),
    (
        "{} look like passwords or keys: they will be kept hidden and temporary.",
        "{} parecem senhas ou chaves: ficarão ocultos e temporários.",
    ),
    (
        "{} looks like a password or key and your settings say never to keep those: it will be left out.",
        "{} parece uma senha ou chave e suas configurações dizem para nunca guardar isso: ficará de fora.",
    ),
    (
        "{} look like passwords or keys and your settings say never to keep those: they will be left out.",
        "{} parecem senhas ou chaves e suas configurações dizem para nunca guardar isso: ficarão de fora.",
    ),
    (
        "{} will be left out by your “Don't save” rules, saved secrets or blanks.",
        "{} ficarão de fora por causa das suas regras de “Não salvar”, de secrets salvos ou de textos em branco.",
    ),
    (
        "{} will be left out because the history is full. Nothing is removed to make room.",
        "{} ficarão de fora porque o histórico está cheio. Nada é removido para abrir espaço.",
    ),
    (
        "Snippets: nothing new to add.",
        "Snippets: nada de novo para adicionar.",
    ),
    (
        "Snippets: {} to add, with {}.",
        "Snippets: {} para adicionar, com {}.",
    ),
    ("{} new folder", "{} pasta nova"),
    ("{} new folders", "{} pastas novas"),
    (
        "Snippets: {} to add to folders you already have.",
        "Snippets: {} para adicionar a pastas que você já tem.",
    ),
    (
        "{} already here: left as they are.",
        "{} já estão aqui: ficam como estão.",
    ),
    (
        "{} shortcuts came with the snippets. They stay off unless you turn them on below.",
        "{} atalhos vieram com os snippets. Eles ficam desligados, a menos que você os ligue abaixo.",
    ),
    ("Back up", "Backup"),
    (
        "A backup holds your settings, snippets (with their pictures), the text in your history and the names of your secrets. The secrets' values stay in the system keychain and are not in the backup.",
        "Um backup guarda suas configurações, os snippets (com as imagens), o texto do seu histórico e os nomes dos seus secrets. Os valores dos secrets ficam no chaveiro do sistema e não vão para o backup.",
    ),
    ("Backups are saved in:", "Os backups são salvos em:"),
    ("No backup yet.", "Ainda não há backup."),
    ("Last backup: {}", "Último backup: {}"),
    ("Back up now", "Fazer backup agora"),
    ("Choose folder…", "Escolher pasta…"),
    ("Use the default folder", "Usar a pasta padrão"),
    ("Show folder", "Mostrar pasta"),
    (
        "There is no backup folder yet: make a backup first.",
        "Ainda não há pasta de backup: faça um backup primeiro.",
    ),
    (
        "ClipCraft never deletes your backups. A folder that iCloud Drive, Dropbox or Syncthing already syncs works well.",
        "O ClipCraft nunca apaga seus backups. Uma pasta que o iCloud Drive, o Dropbox ou o Syncthing já sincronizam funciona bem.",
    ),
    (
        "Restoring adds what a backup holds to what you have and removes nothing. Before it changes anything, ClipCraft saves a backup of how things are now, and you see what will happen first.",
        "Restaurar acrescenta o que há no backup ao que você tem e não remove nada. Antes de mudar qualquer coisa, o ClipCraft salva um backup de como as coisas estão agora, e você vê antes o que vai acontecer.",
    ),
    ("Restore from a backup…", "Restaurar de um backup…"),
    ("Import from another app", "Importar de outro app"),
    (
        "Pick where your things are now. ClipCraft only reads the file, shows what it will add, and adds it without replacing or removing anything. Text that looks like a password or key follows your sensitive-text settings.",
        "Escolha onde suas coisas estão agora. O ClipCraft só lê o arquivo, mostra o que vai adicionar e adiciona sem substituir nem remover nada. Texto que parece senha ou chave segue as suas configurações de texto sensível.",
    ),
    ("Choose file…", "Escolher arquivo…"),
    ("Export", "Exportar"),
    (
        "Export history… is in Privacy & secrets, and each folder of snippets exports from the Snippets screen.",
        "Exportar histórico… fica em Privacidade e secrets, e cada pasta de snippets é exportada na tela Snippets.",
    ),
    (
        "Couldn't save the backup.",
        "Não foi possível salvar o backup.",
    ),
    ("Backup saved: {}", "Backup salvo: {}"),
    (
        "That doesn't look like a ClipCraft backup. To bring in another app's file, use “Import from another app”.",
        "Isso não parece um backup do ClipCraft. Para trazer o arquivo de outro app, use “Importar de outro app”.",
    ),
    ("Restored.", "Restaurado."),
    (
        "{} settings were replaced.",
        "{} configurações foram substituídas.",
    ),
    (
        "How things were before is saved as {}.",
        "Como as coisas estavam antes foi salvo como {}.",
    ),
    (
        "Nothing was restored: a backup of how things are now couldn't be saved first.",
        "Nada foi restaurado: não foi possível salvar antes um backup de como as coisas estão agora.",
    ),
    (
        "Nothing was imported: a backup of how things are now couldn't be saved first.",
        "Nada foi importado: não foi possível salvar antes um backup de como as coisas estão agora.",
    ),
    ("Restore from a backup", "Restaurar de um backup"),
    ("Made by ClipCraft {}.", "Feito pelo ClipCraft {}."),
    ("This is what will happen:", "Isto é o que vai acontecer:"),
    (
        "There are no snippets or history in this backup.",
        "Este backup não tem snippets nem histórico.",
    ),
    (
        "Settings: the same as yours.",
        "Configurações: iguais às suas.",
    ),
    (
        "Also use the settings from the backup ({} differ from yours)",
        "Usar também as configurações do backup ({} diferem das suas)",
    ),
    (
        "Your folder for backups, the start-at-login choice, the window's last place and tour progress are never replaced.",
        "A pasta de backups, a opção de abrir no login, a última posição da janela e o progresso dos tours nunca são substituídos.",
    ),
    (
        "The history limit and the age limit from the backup would remove items you have, so yours are kept.",
        "O limite de histórico e o limite de idade do backup removeriam itens que você tem, então os seus são mantidos.",
    ),
    (
        "Turn on the snippet shortcuts that can be used",
        "Ligar os atalhos de snippet que podem ser usados",
    ),
    (
        "The backup lists secrets this computer doesn't have: {}. Their values are never in a backup, so add them again in Secrets.",
        "O backup lista secrets que este computador não tem: {}. Os valores nunca vão para um backup, então adicione-os de novo em Secrets.",
    ),
    ("Import from {}", "Importar de {}"),
    (
        "Nothing new to add: everything in this file is already here or left out.",
        "Nada de novo para adicionar: tudo neste arquivo já está aqui ou ficou de fora.",
    ),
    (
        "{} entries in the file can't be used (pictures, files, or too long) and are skipped.",
        "{} entradas do arquivo não podem ser usadas (imagens, arquivos ou longas demais) e são ignoradas.",
    ),
    (
        "{} snippet looks like a password or key. Snippets are saved as plain text: keep it in Secrets instead.",
        "{} snippet parece uma senha ou chave. Snippets são salvos como texto simples: guarde-o em Secrets.",
    ),
    (
        "{} snippets look like passwords or keys. Snippets are saved as plain text: keep them in Secrets instead.",
        "{} snippets parecem senhas ou chaves. Snippets são salvos como texto simples: guarde-os em Secrets.",
    ),
    (
        "Nothing you have now is removed or replaced by what is added.",
        "Nada do que você tem agora é removido ou substituído pelo que for adicionado.",
    ),
    (
        "First, ClipCraft saves a backup of how things are now in {}.",
        "Primeiro, o ClipCraft salva um backup de como as coisas estão agora em {}.",
    ),
    (
        "That doesn't look like a {} file.",
        "Isso não parece um arquivo do {}.",
    ),
    (
        "Nothing to import was found in that file.",
        "Não foi encontrado nada para importar nesse arquivo.",
    ),
    ("Backup & import", "Backup e importação"),
    (
        "No history items were added.",
        "Nenhum item foi adicionado ao histórico.",
    ),
    ("Added {} to the history.", "{} adicionados ao histórico."),
    ("{} pinned.", "{} fixados."),
    (
        "{} looks like a password or key and is kept hidden and temporary.",
        "{} parece uma senha ou chave e fica oculto e temporário.",
    ),
    (
        "{} look like passwords or keys and are kept hidden and temporary.",
        "{} parecem senhas ou chaves e ficam ocultos e temporários.",
    ),
    ("{} already there.", "{} já estavam lá."),
    (
        "{} left out: it looks like a password or key.",
        "{} ficou de fora: parece uma senha ou chave.",
    ),
    (
        "{} left out: they look like passwords or keys.",
        "{} ficaram de fora: parecem senhas ou chaves.",
    ),
    (
        "{} left out by your “Don't save” rules, saved secrets or blanks.",
        "{} ficaram de fora pelas suas regras de “Não salvar”, por secrets salvos ou por estarem em branco.",
    ),
    (
        "{} left out: the history is full (nothing was removed to make room).",
        "{} ficaram de fora: o histórico está cheio (nada foi removido para abrir espaço).",
    ),
    ("Text file", "Arquivo de texto"),
    ("CSV file", "Arquivo CSV"),
    ("JSON file", "Arquivo JSON"),
    (
        "Folders and snippets. Clipy keeps its history in its own database, which can't be read.",
        "Pastas e snippets. O Clipy guarda o histórico em um banco de dados próprio, que não pode ser lido.",
    ),
    (
        "In Clipy, open Edit Snippets and choose Export. Pick that XML file.",
        "No Clipy, abra Edit Snippets e escolha Export. Escolha esse arquivo XML.",
    ),
    (
        "The text history, with when each item was copied. Pinned items stay pinned. Pictures and files are left out.",
        "O histórico de texto, com a data em que cada item foi copiado. Itens fixados continuam fixados. Imagens e arquivos ficam de fora.",
    ),
    (
        "Quit Maccy, then pick Storage.sqlite from its folder: Library/Application Support/Maccy. ClipCraft only reads a copy and never changes the original.",
        "Feche o Maccy e escolha Storage.sqlite na pasta dele: Library/Application Support/Maccy. O ClipCraft lê apenas uma cópia e nunca altera o original.",
    ),
    (
        "Each line becomes one history item, the first line at the top. Blank lines are skipped.",
        "Cada linha vira um item do histórico, a primeira linha no topo. Linhas em branco são ignoradas.",
    ),
    (
        "Any plain text file with one thing to keep per line.",
        "Qualquer arquivo de texto simples com uma coisa para guardar por linha.",
    ),
    (
        "A header row with title and content columns (and optionally folder) gives snippets in folders. Without a header, two columns are a title and a text, and one column is history items.",
        "Uma linha de cabeçalho com colunas de título e conteúdo (e, se quiser, pasta) gera snippets em pastas. Sem cabeçalho, duas colunas são um título e um texto, e uma coluna são itens do histórico.",
    ),
    (
        "Save the table as CSV from a spreadsheet or another tool. Commas, semicolons and tabs all work.",
        "Salve a tabela como CSV em uma planilha ou outra ferramenta. Vírgulas, ponto e vírgula e tabulações funcionam.",
    ),
    (
        "A list of texts gives history items. A list of objects with a title and a text (and optionally a folder) gives snippets; with a date or pinned, history items. ClipCraft's history export works too.",
        "Uma lista de textos gera itens do histórico. Uma lista de objetos com título e texto (e, se quiser, pasta) gera snippets; com data ou fixado, itens do histórico. A exportação de histórico do ClipCraft também funciona.",
    ),
    (
        "Any JSON file shaped like that: text, content, title, name, folder, copied, pinned.",
        "Qualquer arquivo JSON nesse formato: text, content, title, name, folder, copied, pinned.",
    ),
    (
        "Snippets and backups are in Backup & import.",
        "Snippets e backups ficam em Backup e importação.",
    ),
    (
        "{} It looks like a {} file: choose it under {}.",
        "{} Parece um arquivo do {}: escolha-o em {}.",
    ),
    (
        "{} shortcut came with the snippets. It stays off unless you turn it on below.",
        "{} atalho veio com os snippets. Ele fica desligado, a menos que você o ligue abaixo.",
    ),
];
