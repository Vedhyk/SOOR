//! Labs › Classic indicator strings: the Labs card title and summary.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Classic indicator", ["Klasyczny wskaźnik", "经典指示器", "クラシックインジケータ", "Klassische Anzeige", "Indicador clásico", "Класичний індикатор"]),
    ("Show SOOR's classic slim red recording bar instead of the dot indicator", ["Pokazuj klasyczny wąski czerwony pasek nagrywania SOOR zamiast wskaźnika kropkowego", "显示 SOOR 经典的细长红色录音条，而不是点阵指示器", "ドットインジケータの代わりに SOOR のクラシックな細い赤い録音バーを表示します", "Zeige den klassischen schmalen roten Aufnahmebalken von SOOR statt der Punktanzeige", "Muestra la clásica barra roja delgada de grabación de SOOR en lugar del indicador de puntos", "Показувати класичну вузьку червону смужку запису SOOR замість точкового індикатора"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Classic indicator", "Indicateur classique"),
    (
        "Show SOOR's classic slim red recording bar instead of the dot indicator",
        "Affichez la fine barre rouge d'enregistrement classique de SOOR au lieu de l'indicateur à points",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Classic indicator", "Indicador clássico"),
    (
        "Show SOOR's classic slim red recording bar instead of the dot indicator",
        "Mostre a clássica barra vermelha fina de gravação do SOOR em vez do indicador de pontos",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Classic indicator", "Классический индикатор"),
    (
        "Show SOOR's classic slim red recording bar instead of the dot indicator",
        "Показывать классическую узкую красную полоску записи SOOR вместо точечного индикатора",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Classic indicator", "Klasszikus jelző"),
    (
        "Show SOOR's classic slim red recording bar instead of the dot indicator",
        "A pontjelző helyett a SOOR klasszikus keskeny piros felvételi sávját jeleníti meg",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Classic indicator", "Klasik gösterge"),
    (
        "Show SOOR's classic slim red recording bar instead of the dot indicator",
        "Nokta göstergesi yerine SOOR'in klasik ince kırmızı kayıt çubuğunu gösterin",
    ),
];
