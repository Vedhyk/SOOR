//! Clean up what I say's strings in the languages whose tables live
//! beside the main one.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

pub(super) const FRENCH: &[(&str, &str)] = &[
    (
        "Use a local endpoint for named Khmer formats.",
        "Utilisez un serveur local pour les formats khmers nommés.",
    ),
    (
        "Choose a unique pinned skill name.",
        "Choisissez un nom unique pour la compétence épinglée.",
    ),
    (
        "Khmer speech formatting",
        "Mise en forme de la dictée khmère",
    ),
    (
        "Recognize business terms and format spoken amounts, dates and times in Khmer",
        "Reconnaître les termes commerciaux et mettre en forme les montants, dates et heures dictés en khmer",
    ),
    ("Clean up Khmer", "Corriger le khmer"),
    (
        "Fix Khmer punctuation, mixed English spacing and vocabulary spellings offline",
        "Corriger hors ligne la ponctuation khmère, les espaces autour des mots anglais et l’orthographe du vocabulaire",
    ),
    ("Khmer phrase spacing", "Espacement des phrases khmères"),
    (
        "Add spaces at natural Khmer phrase boundaries inside long unspaced Khmer text offline",
        "Ajouter hors ligne des espaces aux limites naturelles des phrases dans les longs textes khmers sans espaces",
    ),
    ("Clean up what I say", "Nettoyer ce que je dis"),
    ("Clean up what I say v2", "Nettoyer ce que je dis v2"),
    (
        "Removes ums, repeats, and self-corrections in English, and writes spoken numbers, emails, and links as text",
        "Retire en anglais les « um », les répétitions et les autocorrections, et écrit en texte les nombres, e-mails et liens prononcés",
    ),
    (
        "Test the next cleanup model on English dictations, which also writes spoken numbers, emails, and links as text, from a model folder on this computer",
        "Testez le prochain modèle de nettoyage sur les dictées en anglais, qui écrit aussi en texte les nombres, e-mails et liens prononcés, depuis un dossier de modèle sur cet ordinateur",
    ),
    (
        "Remove ums, repeats, and things you correct out loud from English dictations, with a small model on this Mac that never adds a word",
        "Retire des dictées en anglais les « um », les répétitions et ce que vous corrigez à voix haute, avec un petit modèle sur ce Mac qui n'ajoute jamais un mot",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    (
        "Use a local endpoint for named Khmer formats.",
        "Use um servidor local para formatos em khmer com nome.",
    ),
    (
        "Choose a unique pinned skill name.",
        "Escolha um nome exclusivo para a habilidade fixada.",
    ),
    ("Khmer speech formatting", "Formatação do ditado em khmer"),
    (
        "Recognize business terms and format spoken amounts, dates and times in Khmer",
        "Reconhecer termos comerciais e formatar valores, datas e horas ditados em khmer",
    ),
    ("Clean up Khmer", "Corrigir o khmer"),
    (
        "Fix Khmer punctuation, mixed English spacing and vocabulary spellings offline",
        "Corrigir offline a pontuação khmer, o espaçamento junto a palavras inglesas e a ortografia do vocabulário",
    ),
    ("Khmer phrase spacing", "Espaçamento de frases em khmer"),
    (
        "Add spaces at natural Khmer phrase boundaries inside long unspaced Khmer text offline",
        "Adicionar offline espaços nos limites naturais de frases em textos longos em khmer sem espaços",
    ),
    ("Clean up what I say", "Limpar o que eu digo"),
    ("Clean up what I say v2", "Limpar o que eu digo v2"),
    (
        "Removes ums, repeats, and self-corrections in English, and writes spoken numbers, emails, and links as text",
        "Remove em inglês os “um”, as repetições e as autocorreções, e escreve como texto os números, e-mails e links falados",
    ),
    (
        "Test the next cleanup model on English dictations, which also writes spoken numbers, emails, and links as text, from a model folder on this computer",
        "Teste o próximo modelo de limpeza nos ditados em inglês, que também escreve como texto os números, e-mails e links falados, a partir de uma pasta de modelo neste computador",
    ),
    (
        "Remove ums, repeats, and things you correct out loud from English dictations, with a small model on this Mac that never adds a word",
        "Remove dos ditados em inglês os “um”, as repetições e o que você corrige em voz alta, com um modelo pequeno neste Mac que nunca acrescenta uma palavra",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    (
        "Use a local endpoint for named Khmer formats.",
        "Используйте локальный сервер для именованных кхмерских форматов.",
    ),
    (
        "Choose a unique pinned skill name.",
        "Выберите уникальное имя закреплённого навыка.",
    ),
    ("Khmer speech formatting", "Форматирование кхмерской речи"),
    (
        "Recognize business terms and format spoken amounts, dates and times in Khmer",
        "Распознавать деловые термины и форматировать суммы, даты и время, продиктованные на кхмерском",
    ),
    ("Clean up Khmer", "Исправлять кхмерский текст"),
    (
        "Fix Khmer punctuation, mixed English spacing and vocabulary spellings offline",
        "Исправлять без сети кхмерскую пунктуацию, пробелы рядом с английскими словами и написание слов по словарю",
    ),
    ("Khmer phrase spacing", "Пробелы между кхмерскими фразами"),
    (
        "Add spaces at natural Khmer phrase boundaries inside long unspaced Khmer text offline",
        "Добавлять без сети пробелы на естественных границах фраз в длинном кхмерском тексте без пробелов",
    ),
    ("Clean up what I say", "Очищать сказанное"),
    ("Clean up what I say v2", "Очищать сказанное v2"),
    (
        "Removes ums, repeats, and self-corrections in English, and writes spoken numbers, emails, and links as text",
        "Убирает в английских диктовках «um», повторы и самоисправления, а произнесённые числа, адреса e-mail и ссылки записывает текстом",
    ),
    (
        "Test the next cleanup model on English dictations, which also writes spoken numbers, emails, and links as text, from a model folder on this computer",
        "Проверяйте следующую модель очистки на диктовках на английском: она также записывает произнесённые числа, адреса e-mail и ссылки текстом, из папки модели на этом компьютере",
    ),
    (
        "Remove ums, repeats, and things you correct out loud from English dictations, with a small model on this Mac that never adds a word",
        "Убирает из диктовок на английском «um», повторы и то, что вы поправляете вслух, с помощью небольшой модели на этом Mac, которая никогда не добавляет слов",
    ),
];

/// Hungarian, for the strings above.
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    (
        "Use a local endpoint for named Khmer formats.",
        "A névvel ellátott khmer formátumokhoz használjon helyi kiszolgálót.",
    ),
    (
        "Choose a unique pinned skill name.",
        "Válasszon egyedi nevet a rögzített készséghez.",
    ),
    ("Khmer speech formatting", "Khmer diktálás formázása"),
    (
        "Recognize business terms and format spoken amounts, dates and times in Khmer",
        "Üzleti kifejezések felismerése és khmerül diktált összegek, dátumok és időpontok formázása",
    ),
    ("Clean up Khmer", "Khmer szöveg javítása"),
    (
        "Fix Khmer punctuation, mixed English spacing and vocabulary spellings offline",
        "Khmer írásjelek, angol szavak melletti szóközök és szótári szavak helyesírásának javítása offline",
    ),
    ("Khmer phrase spacing", "Khmer tagolás szóközökkel"),
    (
        "Add spaces at natural Khmer phrase boundaries inside long unspaced Khmer text offline",
        "Szóközök offline beszúrása a természetes kifejezéshatárokhoz hosszú, szóköz nélküli khmer szövegben",
    ),
    ("Clean up what I say", "A kimondottak megtisztítása"),
    ("Clean up what I say v2", "A kimondottak megtisztítása v2"),
    (
        "Removes ums, repeats, and self-corrections in English, and writes spoken numbers, emails, and links as text",
        "Eltávolítja az angol diktálásokból az „um”-okat, az ismétléseket és az önjavításokat, a kimondott számokat, e-mail-címeket és linkeket pedig szövegként írja",
    ),
    (
        "Test the next cleanup model on English dictations, which also writes spoken numbers, emails, and links as text, from a model folder on this computer",
        "Az angol diktálásokon kipróbálhatod a következő tisztító modellt, amely a kimondott számokat, e-mail-címeket és linkeket is szövegként írja, egy modellmappából ezen a számítógépen",
    ),
    (
        "Remove ums, repeats, and things you correct out loud from English dictations, with a small model on this Mac that never adds a word",
        "Eltávolítja az angol diktálásokból az „um”-okat, az ismétléseket és a hangosan kimondott javításokat egy kis modellel ezen a Macen, amely soha nem ad hozzá szót",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    (
        "Use a local endpoint for named Khmer formats.",
        "Adlandırılmış Kmerce biçimler için yerel sunucu kullanın.",
    ),
    (
        "Choose a unique pinned skill name.",
        "Sabitlenmiş beceri için benzersiz bir ad seçin.",
    ),
    ("Khmer speech formatting", "Kmerce dikte biçimlendirmesi"),
    (
        "Recognize business terms and format spoken amounts, dates and times in Khmer",
        "İş terimlerini tanı ve Kmerce söylenen tutarları, tarihleri ve saatleri biçimlendir",
    ),
    ("Clean up Khmer", "Kmerce metni düzelt"),
    (
        "Fix Khmer punctuation, mixed English spacing and vocabulary spellings offline",
        "Kmerce noktalama işaretlerini, İngilizce sözcüklerin çevresindeki boşlukları ve sözlükteki yazımları çevrimdışı düzelt",
    ),
    ("Khmer phrase spacing", "Kmerce ifade boşlukları"),
    (
        "Add spaces at natural Khmer phrase boundaries inside long unspaced Khmer text offline",
        "Boşluksuz uzun Kmerce metinlerde doğal ifade sınırlarına çevrimdışı boşluk ekle",
    ),
    ("Clean up what I say", "Söylediklerimi temizle"),
    ("Clean up what I say v2", "Söylediklerimi temizle v2"),
    (
        "Removes ums, repeats, and self-corrections in English, and writes spoken numbers, emails, and links as text",
        "İngilizce diktelerde “um”ları, tekrarları ve kendi düzeltmelerinizi kaldırır; söylenen sayıları, e-postaları ve bağlantıları metin olarak yazar",
    ),
    (
        "Test the next cleanup model on English dictations, which also writes spoken numbers, emails, and links as text, from a model folder on this computer",
        "Bu bilgisayardaki bir model klasöründen, İngilizce diktelerde söylenen sayıları, e-postaları ve bağlantıları da metin olarak yazan yeni temizleme modelini deneyin",
    ),
    (
        "Remove ums, repeats, and things you correct out loud from English dictations, with a small model on this Mac that never adds a word",
        "Bu Mac'teki, hiçbir zaman kelime eklemeyen küçük bir modelle İngilizce diktelerden “um”ları, tekrarları ve sesli düzelttiğiniz şeyleri kaldırın",
    ),
];
