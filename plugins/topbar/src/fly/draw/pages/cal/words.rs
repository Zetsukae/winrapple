//! The words of the calendar that both of its looks use.

use super::*;

/// Why the reminder was not added.
pub(in crate::fly::draw) fn refused() -> &'static str {
    if crate::rem::bad_time(&REM_TEXT.with_borrow(|t| t.clone())) {
        t!("Такого времени нет: часы от 0 до 23, минуты от 0 до 59", "No such time: hours are 0 to 23, minutes 0 to 59", ar: "وقت غير صحيح: الساعات من 0 إلى 23، والدقائق من 0 إلى 59", ja: "その時刻はありません: 時は 0～23、分は 0～59 です", pt: "Esse horário não existe: horas de 0 a 23, minutos de 0 a 59", zh: "没有这个时间：小时为 0 至 23，分钟为 0 至 59", es: "Esa hora no existe: horas de 0 a 23, minutos de 0 a 59", de: "Diese Uhrzeit gibt es nicht: Stunden 0 bis 23, Minuten 0 bis 59", fr: "Cette heure n’existe pas : heures de 0 à 23, minutes de 0 à 59", tr: "Böyle bir saat yok: saat 0-23, dakika 0-59", tw: "沒有這個時間：小時為 0 至 23，分鐘為 0 至 59", uk: "Такого часу немає: години від 0 до 23, хвилини від 0 до 59", pl: "Nie ma takiej godziny: godziny od 0 do 23, minuty od 0 do 59")
    } else {
        t!("Это время уже прошло: выберите другое", "That time has already passed: pick a later one", ja: "その時刻は過ぎています: 後の時刻を指定してください", pt: "Esse horário já passou: escolha um mais tarde", zh: "该时间已过：请选择之后的时间", es: "Esa hora ya pasó: elige una más tarde", tw: "該時間已過：請選擇較晚的時間", uk: "Цей час уже минув: виберіть інший", fr: "Cette heure est déjà passée : choisissez-en une plus tard", de: "Diese Zeit ist schon vorbei: Wählen Sie eine spätere", tr: "Bu saat geçti: daha geç bir saat seçin", pl: "Ta godzina już minęła: wybierz późniejszą")
    }
}

/// What the empty field shows.
pub(in crate::fly::draw) fn example() -> &'static str {
    t!("Напр. 15:30 позвонить — Enter", "e.g. 15:30 call mum, then Enter", ja: "例: 15:30 電話 — Enter", pt: "ex.: 15:30 ligar — Enter", zh: "例如 15:30 打电话，回车", es: "p. ej., 15:30 llamar a mamá, luego Enter", tw: "例如：15:30 打電話，按 Enter", uk: "Напр. 15:30 зателефонувати — Enter", fr: "15:30 appeler maman, Entrée", de: "z. B. 15:30 Mama anrufen, dann Enter", tr: "15:30 annemi ara, Enter", pl: "np. 15:30 zadzwonić do mamy, potem Enter")
}

/// The heading over the notifications.
pub(in crate::fly::draw) fn notifications() -> &'static str {
    t!("Уведомления", "Notifications", ar: "الإشعارات", ja: "通知", pt: "Notificações", zh: "通知", es: "Notificaciones", de: "Benachrichtigungen", tr: "Bildirimler", tw: "通知", ko: "알림", uk: "Сповіщення", fr: "Notifications", ar: "الإشعارات", de: "Benachrichtigungen", tr: "Bildirimler", pl: "Powiadomienia")
}

/// The button that clears the notifications.
pub(in crate::fly::draw) fn clear() -> &'static str {
    t!("Очистить", "Clear all", ar: "مسح الكل", ja: "すべて消去", pt: "Limpar tudo", zh: "全部清除", es: "Borrar todo", de: "Alle löschen", fr: "Tout effacer", tr: "Hepsini temizle", tw: "全部清除", uk: "Очистити", pl: "Wyczyść wszystko")
}

/// Nothing waits.
pub(in crate::fly::draw) fn none_new() -> &'static str {
    t!("Новых уведомлений нет", "No new notifications", ar: "لا توجد إشعارات جديدة", ja: "新しい通知はありません", pt: "Nenhuma notificação nova", zh: "没有新通知", es: "No hay notificaciones nuevas", de: "Keine neuen Benachrichtigungen", fr: "Aucune nouvelle notification", tr: "Yeni bildirim yok", tw: "沒有新通知", uk: "Нових сповіщень немає", pl: "Brak nowych powiadomień")
}

/// Windows does not let us read them.
pub(in crate::fly::draw) fn not_shared() -> &'static str {
    t!("Windows не отдаёт уведомления", "Windows does not share notifications", ar: "لا يشارك Windows الإشعارات", ja: "Windows が通知を共有していません", pt: "O Windows não compartilha as notificações", zh: "Windows 未提供通知", es: "Windows no comparte las notificaciones", de: "Windows gibt keine Benachrichtigungen weiter", fr: "Windows ne partage pas les notifications", tr: "Windows bildirimleri paylaşmıyor", tw: "Windows 未提供通知", uk: "Windows не передає сповіщення", pl: "Windows nie udostępnia powiadomień")
}
