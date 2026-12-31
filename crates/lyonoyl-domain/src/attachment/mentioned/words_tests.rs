//! What people write when a file goes with their message, and what they write when none does, in
//! every language the words are known in. The second kind are the messages closest to the first:
//! an answer about somebody else's file, a request for one, the same word in its other meaning.

use super::tests::{hands_a_file_over, hands_nothing_over};

#[test]
fn arabic() {
    hands_a_file_over(&[
        "تجدون التقرير الشهري في المرفقات",
        "لقد قمت بارفاق الملف",
        "اليكم الملف النهائي",
        "إليكم سيرتي الذاتية وشهاداتي",
        "مرسل لك الملف بعد التعديل",
    ]);
    hands_nothing_over(&[
        "شكرًا على المرفقات، وصلتني كلها وسأرد عليك غدًا",
        "لم يصلني المرفق، هل يمكنك إرساله مرة أخرى؟",
        "من فضلك أرفق صورة عن الهوية مع ردك",
        "ما زلت أشعر بألم في مرفقي بعد المباراة",
        "هذا المكتب يمكن طيه وتخزينه بسهولة",
    ]);
}

#[test]
fn bengali() {
    hands_a_file_over(&[
        "আপনি যে রিপোর্টটি চেয়েছিলেন, সেটি সংযুক্ত করলাম",
        "টিকিটের কপি অ্যাটাচ করেছি",
        "এই মেইলের সাথে আমার সিভি দিয়েছি",
        "গতকালের কাজের ফাইলগুলো পাঠালাম",
        "chobi gulo attach korechi",
    ]);
    hands_nothing_over(&[
        "আপনার সংযুক্ত ফাইলটি খুলছে না, আবার পাঠাবেন?",
        "তোমার মেইলে কোনো অ্যাটাচমেন্ট পাইনি, আবার পাঠাও",
        "এই মেইলের সাথে একমত হলে আমাকে জানাবেন",
        "তোমার লেখাটার শেষে আরও দুটো লাইন জুড়ে দিলাম",
        "প্রিন্টারটি কম্পিউটারের সঙ্গে সংযুক্ত আছে কি না দেখে নিন",
    ]);
}

#[test]
fn brazilian_portuguese() {
    hands_a_file_over(&[
        "Segue em anexo o relatório de março",
        "Segue foto da peça com defeito",
        "Seguem as notas fiscais de fevereiro",
        "Estou te mandando o arquivo de novo",
        "Aqui estão as fotos do batizado",
    ]);
    hands_nothing_over(&[
        "Não consegui abrir o anexo que você mandou",
        "Seu e-mail chegou sem nenhum arquivo anexado",
        "O ensaio vai ser na sala anexa à igreja",
        "O laudo já foi anexado ao processo",
        "A construtora segue o contrato à risca",
    ]);
}

#[test]
fn chinese() {
    hands_a_file_over(&[
        "会议安排详见附件",
        "附件：报名表、日程安排",
        "附一张我们家小猫的照片",
        "刚才忘了加附件，现在补上",
        "这是我的个人简历，请查收",
    ]);
    hands_nothing_over(&[
        "邮件里没看见附件，请重新发一次",
        "已查收附件，谢谢",
        "你的附件是不是忘了加？",
        "回复时请附上订单号",
        "附件为什么打不开？",
    ]);
}

#[test]
fn english() {
    hands_a_file_over(&[
        "Please find attached the minutes of the meeting",
        "Here's the signed lease, all four pages",
        "I forgot to attach the form, here it is now",
        "Could you look over the attached before Friday?",
        "I'm sending you the presentation for tomorrow",
    ]);
    hands_nothing_over(&[
        "Thanks, I read the attached report last night",
        "You forgot the attachment",
        "Please send me the signed form as an attachment",
        "I'm very attached to that old car",
        "When I attach a photo the window closes",
    ]);
}

#[test]
fn french() {
    hands_a_file_over(&[
        "Vous trouverez ci-joint le compte rendu de la réunion",
        "Je t’envoie le programme en piéce jointe",
        "PJ : relevé d’identité bancaire",
        "L’acte est signé, je vous en joins une copie",
        "Bonjour, voici mon CV et ma lettre de motivation",
    ]);
    hands_nothing_over(&[
        "Merci de me renvoyer le formulaire signé en pièce jointe",
        "Je n’arrive pas à voir la pièce jointe de votre message",
        "Impossible de voir la PJ sur mon téléphone",
        "Merci pour le doc joint, je le lis ce soir",
        "Je vous joins demain matin par téléphone",
    ]);
}

#[test]
fn german() {
    hands_a_file_over(&[
        "Anbei die Rechnung für März",
        "Den Zeitplan entnehmen Sie der Anlage",
        "Bitte füllen Sie das beigefügte Formular aus",
        "Außerdem hänge ich die Teilnehmerliste an",
        "An der Tür ist ein Kratzer, siehe Bild",
    ]);
    hands_nothing_over(&[
        "Im Anhang Ihrer Nachricht war leider nichts zu finden",
        "Bitte schicken Sie mir die Unterlagen als Anhang",
        "Leider war an Ihrer Nachricht keine Datei angehängt",
        "Anbei der Link zur Anmeldung",
        "Ich hänge den Mantel in den Schrank",
    ]);
}

#[test]
fn hindi() {
    hands_a_file_over(&[
        "पिछले महीने की रिपोर्ट अटैच कर दी है, देख लीजिए",
        "पासबुक की प्रति सलग्न है",
        "हम आपको बीमे के दस्तावेज़ भेज रहे हैं",
        "पूरी किताब की पीडीएफ भेज रहा हूँ",
        "Poori list attachment mein hai",
    ]);
    hands_nothing_over(&[
        "आपके पिछले मेल का अटैचमेंट खुल नहीं रहा है",
        "अगली बार बिल भी अटैच कर दीजिएगा",
        "कमरे के साथ अटैच बाथरूम भी है",
        "वे कई वर्षों से समाज सेवा में संलग्न हैं",
        "क्या आप आज फ़ाइल भेज रहे हैं?",
    ]);
}

#[test]
fn indonesian() {
    hands_a_file_over(&[
        "Laporan penjualan bulan Maret terlampir, mohon diperiksa",
        "Proposalnya gue lampirin, tolong dibaca dulu",
        "Berikut file presentasi untuk rapat besok",
        "Gue udah attach revisinya ya",
        "Berikut bukti transfernya, mohon dikonfirmasi",
    ]);
    hands_nothing_over(&[
        "Mohon maaf, Bu, filenya belum terlampir di email Ibu",
        "Dokumen apa saja yang harus saya lampirkan?",
        "Angka di lampiran yang Bapak kirim berbeda dengan data kami",
        "Berikut saya lampirkan tautan untuk rapat besok",
        "Formulir ini dilampirkan saat pendaftaran ulang",
    ]);
}

#[test]
fn japanese() {
    hands_a_file_over(&[
        "見積書を添付いたしますので、ご確認をお願いいたします。",
        "当日の日程は、添付ご覧ください。",
        "結果は別添のとおりです。",
        "すみません、添付忘れてました。",
        "先ほどのメールに資料を添付し忘れました。あらためてお送りします。",
    ]);
    hands_nothing_over(&[
        "先日のメールに添付したファイルをご覧いただけましたか。",
        "履歴書は添付にてお送りください。",
        "あとで添付するので、少し待っていてください。",
        "ファイルの添付を忘れていらっしゃるようです。",
        "申請のときは、領収書も一緒に添付しますか？",
    ]);
}

#[test]
fn korean() {
    hands_a_file_over(&[
        "요청하신 견적서를 첨부합니다",
        "여행 사진 몇 장 첨부할께요",
        "금액은 첨부를 확인해 주시기 바랍니다",
        "회의록을 송부합니다",
        "서명한 계약서를 보냅니다",
    ]);
    hands_nothing_over(&[
        "보내 주신 메일에 첨부된 파일이 열리지 않습니다",
        "지난번 메일에 첨부한 자료는 보셨나요?",
        "신청서에 사진은 어떻게 첨부해요?",
        "붙임 머리 가격이 얼마인지 궁금합니다",
        "계약서 원본은 우편으로 송부드립니다",
    ]);
}

#[test]
fn russian() {
    hands_a_file_over(&[
        "Отчёт за март во вложении",
        "Высылаю договор на согласование",
        "Прикрепил фото с дачи",
        "Вот скан справки, как просили",
        "Забыла приложить смету, исправляюсь",
    ]);
    hands_nothing_over(&[
        "Во вложении ничего нет, пришлите ещё раз",
        "Спасибо за документы во вложении",
        "Вы забыли прикрепить файл",
        "Мы приложили все усилия, чтобы успеть",
        "Обнови приложение на телефоне",
    ]);
}

#[test]
fn spanish() {
    hands_a_file_over(&[
        "Adjunto el informe de ventas de marzo",
        "Se adjuntan los planos del proyecto",
        "Me falto adjuntar el archivo, disculpa",
        "Anexo las fotos del terreno",
        "Te mando el documento para que lo firmes",
    ]);
    hands_nothing_over(&[
        "Gracias, ya leí el archivo adjunto que me mandaste",
        "Tu correo llegó sin los adjuntos",
        "¿Me adjuntas la factura cuando puedas?",
        "El director adjunto te va a llamar mañana",
        "En el anexo la fecha está mal",
    ]);
}

#[test]
fn thai() {
    hands_a_file_over(&[
        "ขอส่งใบเสนอราคาตามไฟล์แนบค่ะ",
        "แนบรูปวันเกิดคุณยายมาให้ดูค่ะ",
        "ขออนุญาตส่งเอกสารเพิ่มเติมค่ะ",
        "แนบ PDF มาให้แล้วค่ะ",
        "ไฟล์เสียงแนบให้แล้วนะครับ",
    ]);
    hands_nothing_over(&[
        "อีเมลเมื่อเช้าคุณไม่ได้แนบอะไรมาเลยครับ",
        "ช่วยแนบไฟล์มาใหม่อีกครั้งได้ไหมครับ",
        "ตัวเลขในไฟล์แนบของคุณไม่ตรงกับใบแจ้งหนี้ครับ",
        "ขอแนบลิงก์ประชุมไว้ตรงนี้ค่ะ",
        "ช่างซ่อมรอยแตกได้แนบเนียนมากค่ะ",
    ]);
}

#[test]
fn turkish() {
    hands_a_file_over(&[
        "Toplantı notlarını ekte bulabilirsiniz",
        "Ekler: Dilekçe ve kimlik fotokopisi",
        "Haftalık raporu ekledim",
        "Talep ettiğiniz belgeleri iletiyorum",
        "Ayrıntılar için ekleri inceleyebilirsiniz",
    ]);
    hands_nothing_over(&[
        "Ekli dosyayı aldım, teşekkür ederim",
        "Toplantı takvimimde ekli değil, yeniden davet gönderir misin?",
        "Seni gruba eklemeyi unutmuşum, şimdi hallettim",
        "Eski dosyayı atıyorum, yedeği sende var mı?",
    ]);
}

#[test]
fn urdu() {
    hands_a_file_over(&[
        "اس مہینے کی رپورٹ منسلک ہے",
        "میں نے سی وی اٹیچ کر دیا ہے",
        "پرانا معاہدہ بھی لف کردیا ہے",
        "آپ کو فائل بھیج رہا ہوں، دیکھ لیجیے",
        "Form attach kr diya hai",
    ]);
    hands_nothing_over(&[
        "آپ کی منسلک فائل نہیں کھل رہی، دوبارہ بھیج دیں",
        "جو فائل آپ نے اٹیچ کی ہے وہ خالی ہے",
        "کیا آپ رسید بھی منسلک کر رہے ہیں؟",
        "یہ اضافی خرچ نئے منصوبے سے منسلک ہے",
        "میری بیٹی اپنی نانی سے بہت اٹیچ ہے",
    ]);
}

#[test]
fn vietnamese() {
    hands_a_file_over(&[
        "Em đính kèm báo cáo tháng 5, anh xem giúp em nhé",
        "Kèm theo đây là biên bản cuộc họp sáng thứ Hai",
        "Em gửi lại báo cáo, có kèm file Excel để anh kiểm tra số liệu",
        "Em xin gửi CV ứng tuyển vị trí kế toán ạ",
    ]);
    hands_nothing_over(&[
        "Em đã nhận được file đính kèm, cảm ơn anh",
        "Anh quên đính kèm file rồi, gửi lại giúp em nhé",
        "Khi nộp hồ sơ, bạn nhớ đính kèm bản sao bằng tốt nghiệp",
        "Suất ăn trưa có cơm và một món mặn, kèm theo là canh và trái cây",
    ]);
}

/// Somebody who sends a link where the file is kept attaches nothing.
#[test]
fn a_link_is_no_file_in_any_language() {
    for (link, file) in [
        ("إليك رابط الملف", "إليك الملف: "),
        ("ফাইলের লিংক পাঠালাম", "রিপোর্ট পাঠালাম: "),
        ("Hier ist der Link zum Bericht", "Hier ist der Bericht: "),
        ("Here is the link to the report", "Here is the report: "),
        (
            "Te envío el enlace al documento",
            "Aquí tienes el documento: ",
        ),
        ("Voici le lien vers le document", "Voici le document : "),
        ("फ़ाइल का लिंक भेज रहा हूँ", "रिपोर्ट भेज रहा हूँ: "),
        ("Saya kirim link dokumen rapat", "Berikut file laporan: "),
        ("資料のリンクを送ります", "資料を共有します："),
        ("자료 링크를 보내드립니다", "자료를 공유드립니다: "),
        ("Aqui está o link do documento", "Te mando o documento: "),
        ("Вот ссылка на отчёт", "Высылаю отчёт: "),
        ("ส่งลิงก์ไฟล์มาให้ครับ", "ส่งไฟล์มาให้ครับ: "),
        ("Dosyanın linkini gönderiyorum", "Raporu gönderiyorum: "),
        ("فائل کا لنک بھیج رہا ہوں", "رپورٹ بھیج رہا ہوں: "),
        ("Em gửi anh link file báo cáo", "Em gửi anh file báo cáo: "),
        ("这是文件的链接", "报告发给你："),
    ] {
        hands_nothing_over(&[link, &format!("{file}https://example.com/report")]);
        // The same words with no address after them are a file.
        hands_a_file_over(&[file.trim_end_matches([' ', ':', '：'])]);
    }
}
