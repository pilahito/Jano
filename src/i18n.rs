//! Idiomas: español (base), inglés, chino simplificado e hindi.
//! El texto en español es la clave; si falta una traducción se muestra en español.
use std::sync::RwLock;

static IDIOMA: RwLock<&'static str> = RwLock::new("es");

pub const IDIOMAS: [&str; 4] = ["es", "en", "zh", "hi"];

/// Idioma del sistema (LANGUAGE / LC_ALL / LANG) si es uno de los soportados; si no, inglés.
fn del_sistema() -> &'static str {
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            for parte in v.split(':') {
                let l = parte.get(..2).unwrap_or("").to_lowercase();
                if let Some(x) = IDIOMAS.iter().find(|x| **x == l) { return x; }
            }
        }
    }
    "en"
}

/// Pone el idioma ("auto" = el del sistema).
pub fn poner(l: &str) {
    let x = if l == "auto" { del_sistema() } else { IDIOMAS.iter().copied().find(|x| *x == l).unwrap_or("es") };
    *IDIOMA.write().unwrap_or_else(|e| e.into_inner()) = x;
}

pub fn actual() -> &'static str {
    *IDIOMA.read().unwrap_or_else(|e| e.into_inner())
}

pub fn nombre_idioma(l: &str) -> String {
    match l {
        "es" => "Español".into(),
        "en" => "English".into(),
        "zh" => "中文".into(),
        "hi" => "हिन्दी".into(),
        _ => t("Automático (el del sistema)"),
    }
}

/// Traduce un texto.
pub fn t(es: &str) -> String {
    let i = match actual() { "en" => 1, "zh" => 2, "hi" => 3, _ => return es.to_string() };
    TABLA.iter().find(|f| f[0] == es).map(|f| f[i]).filter(|x| !x.is_empty()).unwrap_or(es).to_string()
}

/// Traduce y rellena cada "{}" con los argumentos, en orden.
pub fn tf(es: &str, args: &[&str]) -> String {
    let mut s = t(es);
    for a in args {
        if let Some(p) = s.find("{}") { s.replace_range(p..p + 2, a); }
    }
    s
}

/// [español, inglés, chino simplificado, hindi]
const TABLA: &[[&str; 4]] = &[
    ["Forzar cierre de Epic Games", "Force close Epic Games", "强制关闭 Epic Games", "Epic Games को बंद करें"],
    ["Forzar cierre de Fortnite", "Force close Fortnite", "强制关闭 Fortnite", "Fortnite को बंद करें"],
    ["Forzar cierre", "Force close", "强制关闭", "बलपूर्वक बंद करें"],
    ["¿Cerrar {}?", "Close {}?", "关闭 {}？", "{} बंद करें?"],
    ["Se intentará un cierre normal primero. Si no responde, se forzará.", "Jano will try a normal close first, then force it if needed.", "先尝试正常关闭，未响应时再强制关闭。", "पहले सामान्य रूप से बंद करने की कोशिश होगी।"],
    ["Si estás en una partida, saldrás de ella.", "If you are in a match, you will leave it.", "如果你正在比赛，将退出比赛。", "अगर मैच चल रहा है, तो आप उससे बाहर हो जाएंगे।"],
    ["Cerrando {}…", "Closing {}…", "正在关闭 {}…", "{} बंद हो रहा है…"],
    ["No se pudo cerrar {} de forma segura.", "Could not safely close {}.", "无法安全关闭 {}。", "{} को सुरक्षित रूप से बंद नहीं किया जा सका।"],
    ["{} sigue abierto.", "{} is still open.", "{} 仍在运行。", "{} अभी भी खुला है।"],
    ["{} ya estaba cerrado.", "{} was already closed.", "{} 已经关闭。", "{} पहले ही बंद था।"],
    ["{} se ha cerrado.", "{} has closed.", "{} 已关闭。", "{} बंद हो गया।"],
    ["Espera un momento…", "One moment…", "请稍等…", "एक पल रुकें…"],
    ["Ya estás en esta cuenta", "You are already using this account", "此账号已在使用", "यह खाता पहले से सक्रिय है"],
    ["Esta cuenta ya está en uso.", "This account is already active.", "此账号已在使用。", "यह खाता पहले से सक्रिय है।"],
    ["Cambiar a «{}»", "Switch to “{}”", "切换到“{}”", "“{}” पर जाएँ"],
    ["Cerrar y cambiar a «{}»", "Close and switch to “{}”", "关闭并切换到“{}”", "बंद करके “{}” पर जाएँ"],
    ["Opciones de cierre", "Close options", "关闭选项", "बंद करने के विकल्प"],
    ["Cierra Epic Games y lo vuelve a abrir con la cuenta elegida.", "Close Epic Games and reopen it with the selected account.", "关闭 Epic Games，再用所选账号打开。", "चुने गए खाते के साथ Epic Games फिर से खोलें।"],
    ["Si Fortnite está abierto, te pedirá confirmación antes de cerrar la partida.", "If Fortnite is running, Jano asks before ending the match.", "如果 Fortnite 正在运行，退出比赛前会要求确认。", "Fortnite चल रहा हो तो मैच छोड़ने से पहले पुष्टि माँगी जाएगी।"],
    ["Elegida en este PC", "Selected on this PC", "已在此电脑选中", "इस पीसी पर चुना गया"],
    ["Cambia la cuenta de este PC", "Switch accounts on this PC", "切换此电脑上的账号", "इस पीसी पर खाता बदलें"],
    ["Epic controla quién te ve en línea.", "Epic controls who sees you online.", "Epic 控制谁能看到你在线。", "आपको ऑनलाइन कौन देखता है, यह Epic तय करता है।"],
    ["Por qué sigo apareciendo en línea", "Why I still appear online", "为什么我仍显示在线", "मैं अभी भी ऑनलाइन क्यों दिखता हूँ"],
    ["Ayuda para cerrar sesiones en otros dispositivos", "Help signing out on other devices", "在其他设备上退出的帮助", "अन्य डिवाइस से साइन आउट करने में मदद"],
    ["El cambio es local. Jano no comprueba el estado en línea ni cierra sesiones en otros dispositivos.", "Switching is local. Jano does not verify online status or sign out other devices.", "切换仅限本机。Jano 不会验证在线状态，也不会退出其他设备。", "बदलाव स्थानीय है। Jano ऑनलाइन स्थिति नहीं जाँचता और अन्य डिवाइस से साइन आउट नहीं करता।"],
    ["«{}» elegida en este PC. Se conservó «{}». Abriendo Epic…", "“{}” selected on this PC. “{}” was kept. Opening Epic…", "已在此电脑选中「{}」。已保留「{}」。正在打开 Epic…", "इस पीसी पर “{}” चुना गया। “{}” सुरक्षित है। Epic खुल रहा है…"],
    ["«{}» elegida en este PC. Abriendo Epic…", "“{}” selected on this PC. Opening Epic…", "已在此电脑选中「{}」。正在打开 Epic…", "इस पीसी पर “{}” चुना गया। Epic खुल रहा है…"],
    ["Mostrar Epic","Show Epic","显示 Epic","Epic दिखाएँ"],
    ["Abriendo Epic Games…","Opening Epic Games…","正在打开 Epic Games…","Epic Games खुल रहा है…"],
    ["No se pudo iniciar Epic Games Launcher.","Epic Games Launcher could not start.","无法启动 Epic Games 启动器。","Epic Games Launcher शुरू नहीं हुआ।"],
    ["Ventana de Epic abierta. Comprueba el perfil en el launcher.","Epic window opened. Check the profile in the launcher.","Epic 窗口已打开。请在启动器中检查个人资料。","Epic की विंडो खुली है। लॉन्चर में प्रोफ़ाइल जाँचें।"],
    ["Epic está ejecutándose, pero Jano no ve su ventana. Prueba «Mostrar Epic».","Epic is running, but Jano cannot see its window. Try “Show Epic”.","Epic 正在运行，但未找到窗口。请试试「显示 Epic」。","Epic चल रहा है, लेकिन उसकी विंडो नहीं दिख रही। «Epic दिखाएँ» आज़माएँ।"],
    ["Epic está ejecutándose. No se pudo comprobar su ventana.","Epic is running. Its window could not be verified.","Epic 正在运行，无法验证窗口。","Epic चल रहा है। उसकी विंडो की पुष्टि नहीं हुई।"],
    ["Epic no se mantuvo abierto. Prueba «Mostrar Epic».","Epic did not stay open. Try “Show Epic”.","Epic 未保持打开。请试试「显示 Epic」。","Epic खुला नहीं रहा। «Epic दिखाएँ» आज़माएँ।"],
    ["«{}» elegida en este PC.","“{}” selected on this PC.","已在此电脑选中「{}」。","इस पीसी पर “{}” चुना गया।"],
    // Jano 1.2: Minecraft y personalización
    ["Cierra Minecraft antes de cambiar de cuenta.", "Close Minecraft before switching accounts.", "切换账户前请先关闭 Minecraft。", "खाता बदलने से पहले Minecraft बंद करें।"],
    ["No he podido cerrar el launcher de Minecraft. Ciérralo a mano y vuelve a intentarlo.", "I couldn't close the Minecraft launcher. Close it manually and try again.", "无法关闭 Minecraft 启动器。请手动关闭后重试。", "Minecraft लॉन्चर बंद नहीं हो सका। इसे खुद बंद करके फिर से कोशिश करें।"],
    ["Cuenta cambiada a «{}». Abriendo el launcher de Minecraft…", "Switched to “{}”. Opening the Minecraft launcher…", "已切换到“{}”。正在打开 Minecraft 启动器…", "खाता «{}» पर बदला गया। Minecraft लॉन्चर खुल रहा है…"],
    ["No encuentro Prism Launcher ni MultiMC.", "Prism Launcher or MultiMC not found.", "未找到 Prism Launcher 或 MultiMC。", "Prism Launcher या MultiMC नहीं मिला।"],
    ["Hay una partida de Minecraft abierta", "Minecraft is running", "Minecraft 正在运行", "Minecraft चल रहा है"],
    ["Minecraft no está instalado en este PC (Prism Launcher o MultiMC)", "Minecraft isn't installed on this PC (Prism Launcher or MultiMC)", "此电脑未安装 Minecraft（Prism Launcher 或 MultiMC）", "इस पीसी पर Minecraft इंस्टॉल नहीं है (Prism Launcher या MultiMC)"],
    ["Doble clic para entrar · clic derecho: más opciones · el launcher guarda las sesiones; Jano no ve tokens", "Double-click to sign in · right-click: more options · the launcher keeps the sessions; Jano never sees tokens", "双击登录 · 右键：更多选项 · 会话由启动器保存，Jano 不会看到令牌", "साइन इन के लिए डबल-क्लिक · राइट-क्लिक: और विकल्प · सत्र लॉन्चर रखता है; Jano टोकन नहीं देखता"],
    ["Añade la cuenta en el launcher: Cuentas → Añadir Microsoft. Se guardará aquí sola.", "Add the account in the launcher: Accounts → Add Microsoft. It will show up here by itself.", "请在启动器中添加账户：账户 → 添加 Microsoft。它会自动出现在这里。", "लॉन्चर में खाता जोड़ें: Accounts → Add Microsoft। यह अपने-आप यहाँ आ जाएगा।"],
    ["Nombre para la cuenta (opcional; si no, uso el de Minecraft):", "Name for the account (optional; otherwise I use the Minecraft one):", "账户名称（可选；否则使用 Minecraft 名称）：", "खाते का नाम (वैकल्पिक; नहीं तो Minecraft वाला नाम):"],
    ["Quitar del launcher…", "Remove from launcher…", "从启动器移除…", "लॉन्चर से हटाएँ…"],
    ["Quitar del launcher", "Remove from launcher", "从启动器移除", "लॉन्चर से हटाएँ"],
    ["¿Quitar «{}» del launcher de Minecraft?", "Remove “{}” from the Minecraft launcher?", "要从 Minecraft 启动器移除“{}”吗？", "«{}» को Minecraft लॉन्चर से हटाएँ?"],
    ["Se cierra el launcher. Tu cuenta de Microsoft no se borra; solo tendrás que volver a añadirla.", "The launcher will close. Your Microsoft account isn't deleted; you'll just need to add it again.", "启动器将关闭。你的 Microsoft 账户不会被删除，只需重新添加。", "लॉन्चर बंद होगा। आपका Microsoft खाता नहीं हटेगा; बस उसे फिर से जोड़ना होगा।"],
    ["Cuenta quitada del launcher.", "Account removed from the launcher.", "已从启动器移除账户。", "खाता लॉन्चर से हटाया गया।"],
    ["Favorita", "Favorite", "收藏", "पसंदीदा"],
    ["Quitar de favoritas", "Remove from favorites", "取消收藏", "पसंदीदा से हटाएँ"],
    ["Color", "Color", "颜色", "रंग"],
    ["Por defecto", "Default", "默认", "डिफ़ॉल्ट"],
    ["Color de acento", "Accent color", "强调色", "एक्सेंट रंग"],
    ["Del tema", "From theme", "跟随主题", "थीम से"],
    ["Tamaño de tarjetas", "Card size", "卡片大小", "कार्ड का आकार"],
    ["Compacto", "Compact", "紧凑", "छोटा"],
    ["Normal", "Normal", "标准", "सामान्य"],
    ["Grande", "Large", "大", "बड़ा"],
    ["Jade", "Jade", "翡翠绿", "जेड"],
    ["Azul", "Blue", "蓝色", "नीला"],
    ["Violeta", "Violet", "紫色", "बैंगनी"],
    ["Rosa", "Pink", "粉色", "गुलाबी"],
    ["Naranja", "Orange", "橙色", "नारंगी"],
    ["Rojo", "Red", "红色", "लाल"],
    ["{} abierto", "{} open", "{} 已打开", "{} खुला है"],
    ["{} cerrado", "{} closed", "{} 已关闭", "{} बंद है"],
    ["· ciérralo para poder cambiar de cuenta", "· close it to switch accounts", "· 关闭后才能切换账号", "· खाता बदलने के लिए इसे बंद करें"],
    ["Abre el inicio de sesión oficial y guarda la cuenta aquí", "Opens the official sign-in and saves the account here", "打开官方登录并在此保存账号", "आधिकारिक साइन-इन खोलता है और खाता यहाँ सहेजता है"],
    ["Abriendo {} para iniciar sesión…", "Opening {} to sign in…", "正在打开 {} 以登录…", "साइन इन के लिए {} खोल रहे हैं…"],
    ["Actualizaciones", "Updates", "更新", "अपडेट"],
    ["Actualizar", "Refresh", "刷新", "रीफ़्रेश"],
    ["Ahora no", "Not now", "以后再说", "अभी नहीं"],
    ["Ahora se llama «{}».", "It is now called \"{}\".", "现在名为「{}」。", "अब इसका नाम \"{}\" है।"],
    ["Ajustes", "Settings", "设置", "सेटिंग्स"],
    ["Añadir cuenta", "Add account", "添加账号", "खाता जोड़ें"],
    ["Aún no tienes cuentas guardadas", "You have no saved accounts yet", "还没有保存的账号", "अभी कोई सहेजा गया खाता नहीं है"],
    ["Automático (el del sistema)", "Automatic (system language)", "自动（系统语言）", "स्वचालित (सिस्टम की भाषा)"],
    ["Avatar de Steam (por defecto)", "Steam avatar (default)", "Steam 头像（默认）", "Steam अवतार (डिफ़ॉल्ट)"],
    ["Borrar copia", "Delete copy", "删除副本", "कॉपी हटाएँ"],
    ["Borrar copia…", "Delete copy…", "删除副本…", "कॉपी हटाएँ…"],
    ["¿Borrar la copia guardada de «{}»?", "Delete the saved copy of \"{}\"?", "删除「{}」的已保存副本？", "\"{}\" की सहेजी गई कॉपी हटाएँ?"],
    ["Buscando juegos y launchers en tu PC…", "Looking for games and launchers on your PC…", "正在电脑上查找游戏和启动器…", "आपके पीसी पर गेम और लॉन्चर खोज रहे हैं…"],
    ["Buscar ahora", "Check now", "立即检查", "अभी जाँचें"],
    ["Buscar: steam, minecraft, gta, among us…", "Search: steam, minecraft, gta, among us…", "搜索：steam、minecraft、gta、among us…", "खोजें: steam, minecraft, gta, among us…"],
    ["Buscar versiones nuevas al abrir", "Check for new versions on start", "启动时检查新版本", "शुरू होने पर नए संस्करण जाँचें"],
    ["Cambia de cuenta sin cerrar sesión", "Switch accounts without signing out", "无需退出即可切换账号", "साइन आउट किए बिना खाता बदलें"],
    ["Cambiando de cuenta…", "Switching account…", "正在切换账号…", "खाता बदल रहे हैं…"],
    ["Cancelar", "Cancel", "取消", "रद्द करें"],
    ["Cerrar", "Close", "关闭", "बंद करें"],
    ["Cierra el juego de Steam antes de cambiar de cuenta.", "Close the Steam game before switching accounts.", "切换账号前请关闭 Steam 游戏。", "खाता बदलने से पहले Steam गेम बंद करें।"],
    ["Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.", "Close Fortnite (or the Epic game) before switching accounts.", "切换账号前请关闭 Fortnite（或 Epic 游戏）。", "खाता बदलने से पहले Fortnite (या Epic गेम) बंद करें।"],
    ["Claro", "Light", "浅色", "हल्का"],
    ["Colores", "Colors", "颜色", "रंग"],
    ["¿Con qué nombre guardas la cuenta que tiene Epic abierta ahora?", "What name should the account currently open in Epic be saved as?", "当前 Epic 中登录的账号要保存为什么名字？", "Epic में अभी खुले खाते को किस नाम से सहेजें?"],
    ["Copia de «{}» borrada.", "Copy of \"{}\" deleted.", "已删除「{}」的副本。", "\"{}\" की कॉपी हटा दी गई।"],
    ["Cuenta {}", "Account {}", "账号 {}", "खाता {}"],
    ["Cuenta cambiada a «{}». Abriendo Steam…", "Switched to \"{}\". Opening Steam…", "已切换到「{}」。正在打开 Steam…", "\"{}\" पर बदल दिया। Steam खोल रहे हैं…"],
    ["Cuenta cambiada a «{}». Abriendo Epic…", "Switched to \"{}\". Opening Epic…", "已切换到「{}」。正在打开 Epic…", "\"{}\" पर बदल दिया। Epic खोल रहे हैं…"],
    ["Cuenta cambiada a «{}» (guardada «{}»). Abriendo Epic…", "Switched to \"{}\" (saved \"{}\"). Opening Epic…", "已切换到「{}」（已保存「{}」）。正在打开 Epic…", "\"{}\" पर बदल दिया (\"{}\" सहेजा)। Epic खोल रहे हैं…"],
    ["Cuenta guardada como «{}».", "Account saved as \"{}\".", "账号已保存为「{}」。", "खाता \"{}\" के रूप में सहेजा गया।"],
    ["Cuenta quitada de Steam.", "Account removed from Steam.", "已从 Steam 移除账号。", "खाता Steam से हटा दिया गया।"],
    ["Del sistema", "System", "跟随系统", "सिस्टम"],
    ["Descargando actualización…", "Downloading update…", "正在下载更新…", "अपडेट डाउनलोड हो रहा है…"],
    ["Doble clic para entrar · clic derecho: más opciones · Steam guarda las sesiones; Jano no ve contraseñas", "Double-click to sign in · right-click: more options · Steam keeps the sessions; Jano never sees passwords", "双击登录 · 右键：更多选项 · 会话由 Steam 保存，Jano 看不到密码", "साइन इन के लिए डबल-क्लिक · राइट-क्लिक: और विकल्प · सत्र Steam रखता है; Jano पासवर्ड नहीं देखता"],
    ["Doble clic para entrar · clic derecho: más opciones · todo cifrado en tu llavero", "Double-click to sign in · right-click: more options · everything encrypted in your keyring", "双击登录 · 右键：更多选项 · 全部加密保存在密钥环中", "साइन इन के लिए डबल-क्लिक · राइट-क्लिक: और विकल्प · सब कुछ आपके कीरिंग में एन्क्रिप्टेड"],
    ["Doble clic para entrar con esta cuenta", "Double-click to sign in with this account", "双击使用此账号登录", "इस खाते से साइन इन करने के लिए डबल-क्लिक करें"],
    ["Elegir imagen…", "Choose image…", "选择图片…", "छवि चुनें…"],
    ["Elige una cuenta arriba", "Pick an account above", "请在上方选择账号", "ऊपर एक खाता चुनें"],
    ["En cuanto entres, la cuenta se guarda aquí.", "As soon as you sign in, the account is saved here.", "登录后账号会自动保存在这里。", "साइन इन करते ही खाता यहाँ सहेज लिया जाएगा।"],
    ["En uso ahora", "In use now", "正在使用", "अभी उपयोग में"],
    ["Entrar como «{}»", "Sign in as \"{}\"", "以「{}」登录", "\"{}\" के रूप में साइन इन करें"],
    ["Entrar con esta cuenta", "Sign in with this account", "使用此账号登录", "इस खाते से साइन इन करें"],
    ["Epic no se ha cerrado; no cambio nada.", "Epic did not close; nothing was changed.", "Epic 未关闭，未做任何更改。", "Epic बंद नहीं हुआ; कुछ नहीं बदला।"],
    ["Esa cuenta ya estaba guardada como «{}»: la he actualizado.", "That account was already saved as \"{}\"; it has been updated.", "该账号已保存为「{}」，已更新。", "यह खाता पहले से \"{}\" के रूप में सहेजा था; उसे अपडेट कर दिया।"],
    ["Esperando a que inicies sesión", "Waiting for you to sign in", "等待登录", "आपके साइन इन का इंतज़ार"],
    ["Esta es la cuenta en uso ahora", "This is the account in use now", "这是当前正在使用的账号", "यह अभी उपयोग में खाता है"],
    ["Esta versión no trae binario para Linux; ábrela en GitHub.", "This release has no Linux binary; open it on GitHub.", "此版本没有 Linux 程序，请在 GitHub 上查看。", "इस रिलीज़ में Linux बाइनरी नहीं है; इसे GitHub पर खोलें।"],
    ["¿Falta Ubisoft, Battle.net o EA? Su icono aparece aquí cuando su launcher está instalado (Wine, Heroic, Lutris o Bottles). Si no, usa «Imagen propia…».", "Missing Ubisoft, Battle.net or EA? Their icon shows up here when their launcher is installed (Wine, Heroic, Lutris or Bottles). Otherwise use \"Your own image…\".", "缺少 Ubisoft、Battle.net 或 EA？安装其启动器（Wine、Heroic、Lutris 或 Bottles）后图标会出现在这里。否则请用「自定义图片…」。", "Ubisoft, Battle.net या EA नहीं दिख रहा? उनका लॉन्चर (Wine, Heroic, Lutris या Bottles) इंस्टॉल होने पर आइकन यहाँ दिखेगा। नहीं तो \"अपनी छवि…\" इस्तेमाल करें।"],
    ["Fortnite está abierto", "Fortnite is running", "Fortnite 正在运行", "Fortnite चल रहा है"],
    ["Guardar", "Save", "保存", "सहेजें"],
    ["Guardar aquí la sesión actual", "Save the current session here", "将当前会话保存到这里", "मौजूदा सत्र यहाँ सहेजें"],
    ["Guardar la cuenta actual", "Save current account", "保存当前账号", "मौजूदा खाता सहेजें"],
    ["Guardar la cuenta que tengo abierta", "Save the account I have open", "保存当前登录的账号", "अभी खुला खाता सहेजें"],
    ["Hay un juego de Steam abierto", "A Steam game is running", "有 Steam 游戏正在运行", "एक Steam गेम चल रहा है"],
    ["Hay una versión nueva: {}", "A new version is available: {}", "有新版本：{}", "नया संस्करण उपलब्ध है: {}"],
    ["Icono", "Icon", "图标", "आइकन"],
    ["Icono de «{}» cambiado.", "Icon of \"{}\" changed.", "已更改「{}」的图标。", "\"{}\" का आइकन बदल दिया।"],
    ["Idioma", "Language", "语言", "भाषा"],
    ["Imagen propia…", "Your own image…", "自定义图片…", "अपनी छवि…"],
    ["inicia sesión aquí", "sign in here", "在此登录", "यहाँ साइन इन करें"],
    ["Inicia sesión en la ventana de {}.", "Sign in in the {} window.", "请在 {} 窗口中登录。", "{} की विंडो में साइन इन करें।"],
    ["Inicia sesión en la ventana de {}. Se guardará como «{}».", "Sign in in the {} window. It will be saved as \"{}\".", "请在 {} 窗口中登录。将保存为「{}」。", "{} की विंडो में साइन इन करें। इसे \"{}\" के रूप में सहेजा जाएगा।"],
    ["Inicial (por defecto)", "Initial (default)", "首字母（默认）", "पहला अक्षर (डिफ़ॉल्ट)"],
    ["Iniciar sesión", "Sign in", "登录", "साइन इन करें"],
    ["Iniciar sesión en {}", "Sign in to {}", "登录 {}", "{} में साइन इन करें"],
    ["Inicio de sesión cancelado.", "Sign-in cancelled.", "已取消登录。", "साइन इन रद्द किया गया।"],
    ["Inicio de sesión cancelado. Si ya habías entrado, pulsa «Guardar la cuenta actual».", "Sign-in cancelled. If you had already signed in, press \"Save current account\".", "已取消登录。如果已经登录，请点「保存当前账号」。", "साइन इन रद्द। अगर आप पहले ही साइन इन कर चुके थे, तो \"मौजूदा खाता सहेजें\" दबाएँ।"],
    ["Instalar", "Install", "安装", "इंस्टॉल करें"],
    ["Jano está al día.", "Jano is up to date.", "Jano 已是最新版本。", "Jano अप-टू-डेट है।"],
    ["Juegos de Steam", "Steam games", "Steam 游戏", "Steam गेम"],
    ["La copia original no se borra desde aquí.", "The original copy can't be deleted from here.", "原始副本不能在这里删除。", "मूल कॉपी यहाँ से नहीं हटाई जा सकती।"],
    ["La cuenta de Epic no se borra; solo tendrás que volver a iniciar sesión para guardarla.", "The Epic account is not deleted; you'll just need to sign in again to save it.", "Epic 账号不会被删除，只需重新登录即可再次保存。", "Epic खाता नहीं हटेगा; उसे सहेजने के लिए बस फिर से साइन इन करना होगा।"],
    ["La descarga no coincide con la suma SHA-256 publicada; no la instalo.", "The download doesn't match the published SHA-256; not installing it.", "下载文件与发布的 SHA-256 不符，未安装。", "डाउनलोड प्रकाशित SHA-256 से मेल नहीं खाता; इंस्टॉल नहीं किया।"],
    ["Marca «Recordarme» al entrar para que Steam guarde la sesión.", "Tick \"Remember me\" when signing in so Steam keeps the session.", "登录时勾选「记住我」，Steam 才会保存会话。", "साइन इन करते समय \"मुझे याद रखें\" चुनें ताकि Steam सत्र रखे।"],
    ["Más iconos para «{}»", "More icons for \"{}\"", "「{}」的更多图标", "\"{}\" के लिए और आइकन"],
    ["Más iconos (Steam, Ubisoft, juegos…)…", "More icons (Steam, Ubisoft, games…)…", "更多图标（Steam、Ubisoft、游戏…）…", "और आइकन (Steam, Ubisoft, गेम…)…"],
    ["No encuentro colores del sistema (GTK o end4); uso el tema oscuro.", "No system colors found (GTK or end4); using the dark theme.", "未找到系统颜色（GTK 或 end4），使用深色主题。", "सिस्टम के रंग नहीं मिले (GTK या end4); डार्क थीम इस्तेमाल हो रही है।"],
    ["No encuentro ese juego instalado en este PC para sacar su icono.", "That game isn't installed on this PC, so its icon can't be used.", "此电脑未安装该游戏，无法获取其图标。", "यह गेम इस पीसी पर इंस्टॉल नहीं है, इसलिए उसका आइकन नहीं मिला।"],
    ["No existe la cuenta «{}».", "Account \"{}\" doesn't exist.", "账号「{}」不存在。", "खाता \"{}\" मौजूद नहीं है।"],
    ["No hay ninguna sesión de Epic iniciada.", "No Epic session is signed in.", "Epic 当前没有登录会话。", "कोई Epic सत्र साइन इन नहीं है।"],
    ["No hay ninguna sesión de Epic iniciada para guardar.", "No Epic session is signed in to save.", "没有可保存的 Epic 登录会话。", "सहेजने के लिए कोई Epic सत्र साइन इन नहीं है।"],
    ["No he podido cerrar Steam. Ciérralo a mano y vuelve a intentarlo.", "Couldn't close Steam. Close it manually and try again.", "无法关闭 Steam，请手动关闭后重试。", "Steam बंद नहीं हो सका। इसे खुद बंद करके फिर कोशिश करें।"],
    ["No he podido comprobar actualizaciones: {}", "Couldn't check for updates: {}", "无法检查更新：{}", "अपडेट नहीं जाँच सके: {}"],
    ["No he podido preparar esa imagen.", "Couldn't prepare that image.", "无法处理该图片。", "वह छवि तैयार नहीं हो सकी।"],
    ["Nombre para la cuenta (opcional; si no, uso el de Steam):", "Name for the account (optional; otherwise the Steam name is used):", "账号名称（可选，留空则使用 Steam 名称）：", "खाते का नाम (वैकल्पिक; नहीं तो Steam वाला नाम):"],
    ["Oscuro", "Dark", "深色", "गहरा"],
    ["p. ej. Pilahito", "e.g. Pilahito", "例如 Pilahito", "जैसे Pilahito"],
    ["Pasaron 15 minutos sin iniciar sesión. Vuelve a intentarlo.", "15 minutes passed without signing in. Try again.", "15 分钟内未登录，请重试。", "15 मिनट तक साइन इन नहीं हुआ। फिर कोशिश करें।"],
    ["Plataformas", "Platforms", "平台", "प्लेटफ़ॉर्म"],
    ["Pon un nombre para la cuenta.", "Enter a name for the account.", "请输入账号名称。", "खाते का नाम लिखें।"],
    ["Puede tardar unos segundos en abrirse. Si te pide un código de verificación, ponlo allí.", "It may take a few seconds to open. If it asks for a verification code, enter it there.", "可能需要几秒钟才能打开。如需验证码，请在那里输入。", "खुलने में कुछ सेकंड लग सकते हैं। अगर सत्यापन कोड माँगे, तो वहीं डालें।"],
    ["Pulsa «Iniciar sesión» y entra con tu cuenta en la ventana oficial.", "Press \"Sign in\" and log in with your account in the official window.", "点「登录」，在官方窗口中登录你的账号。", "\"साइन इन करें\" दबाएँ और आधिकारिक विंडो में अपने खाते से लॉग इन करें।"],
    ["¿Qué nombre le pongo a la cuenta nueva?", "What should the new account be called?", "新账号叫什么名字？", "नए खाते का नाम क्या रखें?"],
    ["¿Quitar «{}» de la lista de cuentas de Steam?", "Remove \"{}\" from Steam's account list?", "从 Steam 账号列表中移除「{}」？", "\"{}\" को Steam की खाता सूची से हटाएँ?"],
    ["Quitar de Steam", "Remove from Steam", "从 Steam 移除", "Steam से हटाएँ"],
    ["Quitar de Steam…", "Remove from Steam…", "从 Steam 移除…", "Steam से हटाएँ…"],
    ["Renombrar", "Rename", "重命名", "नाम बदलें"],
    ["Renombrar…", "Rename…", "重命名…", "नाम बदलें…"],
    ["Renombrar cuenta", "Rename account", "重命名账号", "खाते का नाम बदलें"],
    ["Se abrirá la ventana oficial de {} para que inicies sesión allí (tu contraseña nunca pasa por esta app).\nEn cuanto entres, la cuenta se guarda aquí sola.", "The official {} window will open so you can sign in there (your password never goes through this app).\nAs soon as you sign in, the account is saved here automatically.", "将打开官方 {} 窗口供你登录（密码不会经过本应用）。\n登录后账号会自动保存在这里。", "साइन इन के लिए {} की आधिकारिक विंडो खुलेगी (आपका पासवर्ड इस ऐप से नहीं गुज़रता)।\nसाइन इन करते ही खाता यहाँ अपने आप सहेज लिया जाएगा।"],
    ["Se cierra Steam. La cuenta no se borra; solo tendrás que volver a iniciar sesión.", "Steam will close. The account isn't deleted; you'll just need to sign in again.", "Steam 将关闭。账号不会被删除，只需重新登录。", "Steam बंद होगा। खाता नहीं हटेगा; बस फिर से साइन इन करना होगा।"],
    ["se renueva al usarla", "renews when used", "使用时自动续期", "उपयोग करने पर नवीनीकृत"],
    ["Sesión actual guardada en «{}».", "Current session saved in \"{}\".", "当前会话已保存到「{}」。", "मौजूदा सत्र \"{}\" में सहेजा गया।"],
    ["Sesión iniciada y guardada como «{}».", "Signed in and saved as \"{}\".", "已登录并保存为「{}」。", "साइन इन हो गया और \"{}\" के रूप में सहेजा गया।"],
    ["Sí, quitar", "Yes, remove", "确定移除", "हाँ, हटाएँ"],
    ["Steam no está instalado en este PC", "Steam isn't installed on this PC", "此电脑未安装 Steam", "इस पीसी पर Steam इंस्टॉल नहीं है"],
    ["Tema Papirus", "Papirus theme", "Papirus 主题", "Papirus थीम"],
    ["Tus iconos", "Your icons", "你的图标", "आपके आइकन"],
    ["válida hasta {}", "valid until {}", "有效期至 {}", "{} तक मान्य"],
    ["Ver novedades", "What's new", "查看更新内容", "नया क्या है"],
    ["Versión {}", "Version {}", "版本 {}", "संस्करण {}"],
    ["Versión {} instalada. Cierra y vuelve a abrir Jano.", "Version {} installed. Close and reopen Jano.", "已安装版本 {}。请关闭并重新打开 Jano。", "संस्करण {} इंस्टॉल हो गया। Jano बंद करके फिर खोलें।"],
    ["Ya hay una cuenta llamada «{}». Elige otro nombre.", "There's already an account called \"{}\". Pick another name.", "已有名为「{}」的账号，请换一个名字。", "\"{}\" नाम का खाता पहले से है। दूसरा नाम चुनें।"],
    // Heroic Games Launcher
    ["Heroic Games Launcher no está instalado en este PC", "Heroic Games Launcher isn't installed on this PC", "此电脑未安装 Heroic Games Launcher", "इस पीसी पर Heroic Games Launcher इंस्टॉल नहीं है"],
    ["Cambiar y abrir Heroic", "Switch and open Heroic", "切换并打开 Heroic", "बदलें और Heroic खोलें"],
    ["Cambia la cuenta de Heroic y lo abre al momento.", "Switches the Heroic account and opens it right away.", "切换 Heroic 账号并立即打开。", "Heroic खाता बदलकर उसे तुरंत खोलता है।"],
    ["Mostrar Heroic", "Show Heroic", "显示 Heroic", "Heroic दिखाएँ"],
    ["Abriendo Heroic Games Launcher…", "Opening Heroic Games Launcher…", "正在打开 Heroic Games Launcher…", "Heroic Games Launcher खुल रहा है…"],
    ["Forzar cierre de Heroic", "Force close Heroic", "强制关闭 Heroic", "Heroic को बलपूर्वक बंद करें"],
    ["Doble clic para entrar · clic derecho: más opciones · sesiones cifradas en tu llavero (aisladas de Epic)", "Double-click to sign in · right-click: more options · sessions encrypted in your keyring (separate from Epic)", "双击登录 · 右键：更多选项 · 会话加密保存在密钥环中（与 Epic 隔离）", "साइन इन के लिए डबल-क्लिक · राइट-क्लिक: और विकल्प · सत्र आपके कीरिंग में एन्क्रिप्टेड (Epic से अलग)"],
    ["Inicia sesión en Heroic. Se guardará automáticamente y si cancelas se restaurará la cuenta previa.", "Sign in to Heroic. It will be saved automatically and canceling restores the previous account.", "请在 Heroic 中登录。将自动保存，取消则会恢复之前的账号。", "Heroic में साइन इन करें। यह अपने आप सहेजा जाएगा और रद्द करने पर पिछला खाता बहाल होगा।"],
    ["¿Con qué nombre guardas la cuenta que tiene Heroic abierta ahora?", "What name should the account currently open in Heroic be saved as?", "当前 Heroic 中登录的账号要保存为什么名字？", "Heroic में अभी खुले खाते को किस नाम से सहेजें?"],
    ["No hay ninguna sesión de Heroic iniciada.", "No Heroic session is signed in.", "Heroic 当前没有登录会话。", "कोई Heroic सत्र साइन इन नहीं है।"],
    ["No hay ninguna sesión de Heroic iniciada para guardar.", "No Heroic session is signed in to save.", "没有可保存的 Heroic 登录会话。", "सहेजने के लिए कोई Heroic सत्र साइन इन नहीं है।"],
    ["La copia de Heroic no se borra en el launcher; solo tendrás que volver a iniciar sesión para guardarla.", "Your Heroic account isn't deleted; you'll just need to sign in again to save it.", "Heroic 账号不会被删除，只需重新登录即可再次保存。", "Heroic खाता नहीं हटेगा; उसे सहेजने के लिए बस फिर से साइन इन करना होगा।"],
    ["Jano cerrará Fortnite y Heroic para abrir «{}».", "Jano will close Fortnite and Heroic to open “{}”.", "Jano 将关闭 Fortnite 和 Heroic 以打开「{}」。", "Jano «{}» खोलने के लिए Fortnite और Heroic को बंद करेगा।"],
    ["Cerrar y cambiar", "Close and switch", "关闭并切换", "बंद करके बदलें"],
    ["Cerrar Fortnite y cambiar de cuenta", "Close Fortnite and switch account", "关闭 Fortnite 并切换账号", "Fortnite बंद करके खाता बदलें"],
    ["Jano cerrará Fortnite y Epic Games para abrir «{}».", "Jano will close Fortnite and Epic Games to open “{}”.", "Jano 将关闭 Fortnite 和 Epic Games 以打开「{}」。", "Jano «{}» खोलने के लिए Fortnite और Epic Games को बंद करेगा।"],
    ["Cerrando Fortnite antes del cambio…", "Closing Fortnite before switching…", "切换前正在关闭 Fortnite…", "बदलने से पहले Fortnite बंद हो रहा है…"],
    ["«{}» elegida en Heroic.", "“{}” selected in Heroic.", "已在 Heroic 中选中「{}」。", "Heroic में «{}» चुना गया।"],
    ["Inicio de sesión cancelado. Se restauró la cuenta previa.", "Sign-in cancelled. Previous account restored.", "已取消登录，已恢复之前的账号。", "साइन इन रद्द। पिछला खाता बहाल कर दिया गया।"],
    ["Cierra el otro juego de Epic antes de cambiar de cuenta.", "Close the other Epic game before switching accounts.", "切换账号前请关闭其他 Epic 游戏。", "खाता बदलने से पहले दूसरा Epic गेम बंद करें।"],
    ["Fortnite no respondió al cierre. Usa «Forzar cierre de Fortnite» y vuelve a intentarlo.", "Fortnite didn't respond to closing. Use “Force close Fortnite” and try again.", "Fortnite 未响应关闭，请使用「强制关闭 Fortnite」后重试。", "Fortnite बंद होने का जवाब नहीं दिया। «Fortnite को बंद करें» आज़माएँ।"],
    ["Cambia la sesión en Heroic sin abrirlo.", "Switches the Heroic session without opening it.", "仅切换 Heroic 会话而不打开。", "Heroic खोले बिना सत्र बदलता है।"],
    ["Cambiar cuenta", "Switch account", "切换账号", "खाता बदलें"],
    ["No se encontró Heroic instalado.", "Heroic installation not found.", "未找到已安装的 Heroic。", "Heroic इंस्टॉलेशन नहीं मिला।"],
    ["Esta cuenta ya está guardada en el llavero.", "This account is already saved in the keyring.", "此账号已保存在密钥环中。", "यह खाता पहले से कीरिंग में सहेजा गया है।"],
    ["Heroic ya estaba cerrado.", "Heroic was already closed.", "Heroic 已经关闭。", "Heroic पहले ही बंद था।"],
    ["Esta instalación está gestionada por el sistema. Actualiza Jano con tu gestor de paquetes.", "This installation is managed by the system. Update Jano with your package manager.", "此安装由系统管理。请使用你的包管理器更新 Jano。", "यह इंस्टॉलेशन सिस्टम द्वारा प्रबंधित है। अपने पैकेज मैनेजर से Jano अपडेट करें।"],
    ["Actualízala con tu gestor de paquetes", "Update it with your package manager", "请通过包管理器更新", "इसे अपने पैकेज मैनेजर से अपडेट करें"],
    ["Tus cuentas de Epic guardadas", "Your saved Epic accounts", "你已保存的 Epic 账号", "आपके सहेजे गए Epic खाते"],
    ["Entrar en Heroic", "Sign in to Heroic", "在 Heroic 中登录", "Heroic में साइन इन करें"],
    ["Heroic y Epic Games usan tokens distintos: inicia sesión una vez en Heroic con la cuenta que elijas y Jano la guardará sola.", "Heroic and Epic Games use separate tokens: sign in once inside Heroic and Jano will save it automatically.", "Heroic 和 Epic Games 使用不同的令牌：在 Heroic 中登录一次，Jano 会自动保存。", "Heroic और Epic Games अलग-अलग टोकन उपयोग करते हैं: Heroic में एक बार साइन इन करें और Jano इसे अपने-आप सहेज लेगा।"],
    // Personalización de interfaz y fondos de juegos
    ["Personalizar interfaz", "Customize interface", "自定义界面", "इंटरफ़ेस कस्टमाइज़ करें"],
    ["Fondo de ventana", "Window background", "窗口背景", "विंडो पृष्ठभूमि"],
    ["Ninguno", "None", "无", "कोई नहीं"],
    ["Aleatorio", "Random", "随机", "रैंडम"],
    ["Juego", "Game", "游戏", "गेम"],
    ["Imagen", "Image", "图片", "छवि"],
    ["Otro fondo", "Next background", "换一张背景", "अगली पृष्ठभूमि"],
    ["Fuente de juegos", "Game source", "游戏来源", "गेम स्रोत"],
    ["Todas", "All", "全部", "सभी"],
    ["Rotación automática", "Auto-rotate", "自动轮换", "अपने-आप बदलें"],
    ["Solo al abrir", "On startup only", "仅启动时", "केवल शुरू होने पर"],
    ["Intensidad del fondo", "Background opacity", "背景不透明度", "पृष्ठभूमि की पारदर्शिता"],
    ["Tarjetas translúcidas", "Translucent cards", "半透明卡片", "पारदर्शी कार्ड"],
    ["Redondeo de tarjetas", "Card corner radius", "卡片圆角", "कार्ड कोने की गोलाई"],
    ["Elegir fondo de juego", "Choose game background", "选择游戏背景", "गेम पृष्ठभूमि चुनें"],
    ["Buscando fondos en tus juegos…", "Scanning your games for backgrounds…", "正在扫描你的游戏背景…", "आपके गेम की पृष्ठभूमि खोज रहे हैं…"],
    ["No se encontraron fondos de juegos en este PC.", "No game backgrounds were found on this PC.", "此电脑未找到游戏背景。", "इस पीसी पर कोई गेम पृष्ठभूमि नहीं मिली।"],
    ["Buscar juego…", "Search game…", "搜索游戏…", "गेम खोजें…"],
    ["Elegir juego…", "Choose game…", "选择游戏…", "गेम चुनें…"],
    ["La operación terminó de forma inesperada.", "The operation ended unexpectedly.", "操作意外结束。", "ऑपरेशन अप्रत्याशित रूप से समाप्त हुआ।"],
];

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn traduce_y_rellena() {
        poner("en");
        assert_eq!(tf("Entrar como «{}»", &["Pepe"]), "Sign in as \"Pepe\"");
        assert_eq!(t("texto sin traducir"), "texto sin traducir");
        poner("es");
        assert_eq!(tf("Cuenta {}", &["2"]), "Cuenta 2");
    }

    #[test]
    fn todas_las_filas_tienen_los_mismos_huecos() {
        for f in TABLA {
            let n = f[0].matches("{}").count();
            for x in &f[1..] { assert_eq!(x.matches("{}").count(), n, "{}", f[0]); }
        }
    }
}
