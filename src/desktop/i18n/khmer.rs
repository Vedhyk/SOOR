//! Khmer interface copy. Untranslated advanced controls keep their English labels.
pub(super) fn tr(source: &str) -> &str {
    match source {
        "Area" => "តំបន់",
        "Window" => "បង្អួច",
        "Screen" => "អេក្រង់",
        "Screen Recording" => "ការថតអេក្រង់",
        "SOOR needs {}" => "SOOR ត្រូវការសិទ្ធិ{}",
        "{} allowed" => "បានអនុញ្ញាត{}",
        "{} is on" => "បានបើក{}",
        "turn SOOR on in System Settings" => "បើក SOOR ក្នុងការកំណត់ប្រព័ន្ធ",
        "restart SOOR to start annotating" => "បើក SOOR ឡើងវិញដើម្បីគូសចំណាំ",
        "to hear you" => "ដើម្បីស្ដាប់អ្នក",
        "to follow your clicks" => "ដើម្បីតាមការចុច",
        "All rules…" => "ច្បាប់ទាំងអស់…",
        "All sessions" => "វគ្គទាំងអស់",
        "Always send" => "ផ្ញើជានិច្ច",
        "Always…" => "ជានិច្ច…",
        "Annotation copied" => "បានចម្លងចំណាំ",
        "Any window of this app" => "គ្រប់បង្អួចនៃកម្មវិធីនេះ",
        "Auto-send rules" => "ច្បាប់ផ្ញើស្វ័យប្រវត្តិ",
        "Cancel send" => "បោះបង់ការផ្ញើ",
        "Choose another session" => "ជ្រើសវគ្គផ្សេង",
        "Computer audio" => "សំឡេងកុំព្យូទ័រ",
        "Couldn't copy" => "ចម្លងមិនបាន",
        "Couldn't save" => "រក្សាទុកមិនបាន",
        "Couldn't start" => "ចាប់ផ្ដើមមិនបាន",
        "Discard" => "លុបចោល",
        "Draw" => "គូរ",
        "Frame rate" => "ចំនួនរូបក្នុងមួយវិនាទី",
        "Inspect" => "ពិនិត្យ",
        "Keep recording" => "បន្តថត",
        "Kept" => "បានរក្សាទុក",
        "Looking for sessions…" => "កំពុងរកវគ្គ…",
        "No microphone" => "គ្មានមីក្រូហ្វូន",
        "No sessions match" => "រកមិនឃើញវគ្គ",
        "Open the annotation" => "បើកចំណាំ",
        "Options" => "ជម្រើស",
        "Paste into the current field" => "បិទភ្ជាប់ត្រង់នេះ",
        "Processing…" => "កំពុងដំណើរការ…",
        "Quality" => "គុណភាព",
        "Queued" => "រង់ចាំផ្ញើ",
        "Recent" => "ថ្មីៗ",
        "Record computer audio" => "ថតសំឡេងកុំព្យូទ័រ",
        "Record screen" => "ថតអេក្រង់",
        "Record" => "ថត",
        "Remember" => "ចងចាំ",
        "Rule saved" => "បានរក្សាទុកច្បាប់",
        "Same as dictation" => "ដូចការសរសេរតាមសំឡេង",
        "Save rule" => "រក្សាទុកច្បាប់",
        "Search sessions…" => "ស្វែងរកវគ្គ…",
        "Send to" => "ផ្ញើទៅ",
        "Send to…" => "ផ្ញើទៅ…",
        "Send" => "ផ្ញើ",
        "Sending…" => "កំពុងផ្ញើ…",
        "Sent" => "បានផ្ញើ",
        "Source" => "ប្រភព",
        "Suggested" => "បានណែនាំ",
        "Taken back" => "បានដកវិញ",
        "Terminal folder, and folders in it" => "ថត Terminal និងថតរង",
        "The project's newest session" => "វគ្គថ្មីបំផុតនៃគម្រោង",
        "The whole site" => "គេហទំព័រទាំងមូល",
        "This page and pages under it" => "ទំព័រនេះ និងទំព័ររង",
        "This session, always" => "វគ្គនេះជានិច្ច",
        "Undo" => "មិនធ្វើវិញ",
        "When I annotate" => "ពេលខ្ញុំគូសចំណាំ",
        "already sent" => "បានផ្ញើរួច",
        "always" => "ជានិច្ច",
        "no speech" => "គ្មានសំឡេងនិយាយ",
        "no suggestions" => "គ្មានសំណើ",
        "queued" => "រង់ចាំផ្ញើ",
        "session" => "វគ្គ",
        "taken back" => "បានដកវិញ",
        "to" => "ទៅ",
        "to…" => "ទៅ…",
        "Already sent to {}" => "បានផ្ញើទៅ {} រួច",
        "Couldn't send to {}" => "ផ្ញើទៅ {} មិនបាន",
        "Queued for {}" => "រង់ចាំផ្ញើទៅ {}",
        "Search {}" => "ស្វែងរក {}",
        "Send to {}" => "ផ្ញើទៅ {}",
        "Sending to {}" => "កំពុងផ្ញើទៅ {}",
        "Sent to {}" => "បានផ្ញើទៅ {}",
        "Recording meeting…" => "កំពុងថតប្រជុំ",
        "Restart after meeting" => "ចាប់ផ្ដើមឡើងវិញក្រោយប្រជុំ",
        "Saving recording…" => "កំពុងរក្សាទុកសំឡេង…",
        "Use a local endpoint for named Khmer formats." => "សូមប្រើសេវាក្នុងឧបករណ៍សម្រាប់ទម្រង់ខ្មែរដែលមានឈ្មោះ។",
        "Choose a unique pinned skill name." => "សូមជ្រើសរើសឈ្មោះជំនាញដែលបានខ្ទាស់ និងមិនស្ទួន។",
        "Khmer speech formatting" => "ទម្រង់អត្ថបទពីសំឡេងខ្មែរ",
        "Recognize business terms and format spoken amounts, dates and times in Khmer" => {
            "សម្គាល់ពាក្យអាជីវកម្ម និងរៀបចំទម្រង់ចំនួនទឹកប្រាក់ កាលបរិច្ឆេទ និងម៉ោងដែលនិយាយជាភាសាខ្មែរ"
        }
        "Clean up Khmer" => "កែសម្រួលអត្ថបទខ្មែរ",
        "Fix Khmer punctuation, mixed English spacing and vocabulary spellings offline" => {
            "កែសញ្ញាវណ្ណយុត្តិខ្មែរ ចន្លោះពាក្យអង់គ្លេស និងអក្ខរាវិរុទ្ធតាមវចនានុក្រមផ្ទាល់ខ្លួនដោយមិនប្រើអ៊ីនធឺណិត"
        }
        "Khmer phrase spacing" => "ដកឃ្លាខ្មែរតាមឃ្លា",
        "Add spaces at natural Khmer phrase boundaries inside long unspaced Khmer text offline" => {
            "បន្ថែមដកឃ្លាតាមព្រំដែនឃ្លាខ្មែរធម្មជាតិ ក្នុងប្រយោគខ្មែរវែងៗដែលគ្មានដកឃ្លា ដោយមិនប្រើអ៊ីនធឺណិត"
        }
        "Payment under review" => "កំពុងពិនិត្យការទូទាត់",
        "Do not pay again. Keep your receipt and contact support." => {
            "សូមកុំទូទាត់ម្ដងទៀត។ រក្សាបង្កាន់ដៃទុក ហើយទាក់ទងផ្នែកជំនួយ។"
        }
        "License" => "អាជ្ញាបណ្ណ",
        "SOOR Lifetime" => "SOOR ពេញមួយជីវិត",
        "SOOR Pro · Monthly" => "SOOR Pro · ប្រចាំខែ",
        "SOOR Pro · Yearly" => "SOOR Pro · ប្រចាំឆ្នាំ",
        "SOOR Team" => "SOOR សម្រាប់ក្រុម",
        "Monthly · $1.99" => "ប្រចាំខែ · $1.99",
        "Yearly · $7.99" => "ប្រចាំឆ្នាំ · $7.99",
        "Lifetime · $9.99" => "ពេញមួយជីវិត · $9.99",
        "This action requires SOOR Pro." => "មុខងារនេះតម្រូវឱ្យមាន SOOR Pro។",
        "Creating ABA KHQR checkout…" => "កំពុងបង្កើតកូដ ABA KHQR…",
        "Could not create checkout. Try again." => "មិនអាចបង្កើតកូដទូទាត់បានទេ។ សូមសាកល្បងម្ដងទៀត។",
        "Checking payment…" => "កំពុងពិនិត្យការទូទាត់…",
        "Could not check payment. Retrying…" => "មិនអាចពិនិត្យការទូទាត់បានទេ។ កំពុងសាកល្បងម្ដងទៀត…",
        "Payment received. Retrying activation…" => "បានទទួលការទូទាត់។ កំពុងព្យាយាមបើកអាជ្ញាបណ្ណម្ដងទៀត…",
        "Payment confirmed. {} is active." => "ការទូទាត់បានជោគជ័យ។ {} ដំណើរការហើយ។",
        "Order expired. Create a new QR code." => "ការបញ្ជាទិញផុតកំណត់ហើយ។ សូមបង្កើតកូដ QR ថ្មី។",
        "Waiting for payment…" => "កំពុងរង់ចាំការទូទាត់…",
        "KHQR copied." => "បានចម្លង KHQR។",
        "Could not copy KHQR." => "មិនអាចចម្លង KHQR បានទេ។",
        "ABA Bakong KHQR code" => "កូដ KHQR សម្រាប់ ABA និងបាគង",
        "Active offline license · Order {order} · {holder}" => {
            "អាជ្ញាបណ្ណក្រៅបណ្ដាញ · លេខបញ្ជាទិញ {order} · {holder}"
        }
        "Remove key" => "ដកលេខកូដ",
        "Could not remove the license." => "មិនអាចដកអាជ្ញាបណ្ណបានទេ។",
        "License removed from this device." => "បានដកអាជ្ញាបណ្ណចេញពីឧបករណ៍នេះ។",
        "SOOR trial · {} days left" => "សាកល្បង SOOR · នៅសល់ {} ថ្ងៃ",
        "All Pro features unlocked for 7 days. Upgrade anytime with ABA KHQR." => {
            "ប្រើមុខងារ Pro ទាំងអស់បាន ៧ ថ្ងៃ។ អ្នកអាចទិញតាម ABA KHQR បានគ្រប់ពេល។"
        }
        "SOOR Pro · Expired" => "SOOR Pro · ផុតកំណត់",
        "Local Khmer & English stay free forever. Renew anytime with ABA KHQR." => {
            "ការបម្លែងសំឡេងខ្មែរ និងអង់គ្លេសលើម៉ាស៊ីននៅតែឥតគិតថ្លៃ។ បន្តសុពលភាពតាម ABA KHQR។"
        }
        "SOOR Free · Unlimited local" => "SOOR ឥតគិតថ្លៃ · ប្រើលើម៉ាស៊ីនដោយគ្មានកំណត់",
        "Local Khmer & English are free forever. Unlock Pro features with ABA KHQR." => {
            "បម្លែងសំឡេងខ្មែរ និងអង់គ្លេសលើម៉ាស៊ីនឥតគិតថ្លៃ។ ទិញ Pro តាម ABA KHQR។"
        }
        "Enter key" => "បញ្ចូលលេខកូដ",
        "Plan" => "គម្រោង",
        "Choose a plan before creating a QR code." => "ជ្រើសរើសគម្រោងមុនពេលបង្កើតកូដ QR។",
        "Open page" => "បើកទំព័រ",
        "Could not open checkout." => "មិនអាចបើកទំព័រទូទាត់បានទេ។",
        "Copy KHQR" => "ចម្លង KHQR",
        "Check now" => "ពិនិត្យឥឡូវ",
        "Scan with ABA Mobile or Bakong" => "ស្កេនតាម ABA Mobile ឬបាគង",
        "${usd} ({khr} KHR) · Order {order}" => "${usd} ({khr} រៀល) · លេខបញ្ជាទិញ {order}",
        "Payment is checked automatically." => "ប្រព័ន្ធពិនិត្យការទូទាត់ដោយស្វ័យប្រវត្តិ។",
        "License activated offline." => "បានបើកអាជ្ញាបណ្ណដោយមិនប្រើអ៊ីនធឺណិត។",
        "Could not activate. Check the key and its expiry." => {
            "មិនអាចបើកអាជ្ញាបណ្ណបានទេ។ សូមពិនិត្យលេខកូដ និងកាលបរិច្ឆេទផុតកំណត់។"
        }
        "SOOR license key" => "លេខកូដអាជ្ញាបណ្ណ SOOR",
        "Paste a license key or recovery code" => "បិទភ្ជាប់លេខកូដអាជ្ញាបណ្ណ ឬលេខកូដស្ដារ",
        "License restored." => "បានស្ដារអាជ្ញាបណ្ណឡើងវិញ។",
        "Could not recover. Check your code, payment and connection." => {
            "ស្ដារមិនបានទេ។ សូមពិនិត្យលេខកូដ ការទូទាត់ និងការតភ្ជាប់។"
        }
        "Recovering license…" => "កំពុងស្ដារអាជ្ញាបណ្ណ…",
        "Could not copy to clipboard." => "មិនអាចចម្លងបានទេ។",
        "License backup" => "ច្បាប់ចម្លងអាជ្ញាបណ្ណ",
        "Copy license key" => "ចម្លងលេខកូដអាជ្ញាបណ្ណ",
        "Copy recovery code" => "ចម្លងលេខកូដស្ដារ",
        "Backup copied. Keep it private." => "បានចម្លងហើយ។ សូមរក្សាជាសម្ងាត់។",
        "Save privately. Anyone with this code can use your license." => {
            "សូមរក្សាជាសម្ងាត់។ អ្នកមានលេខកូដនេះអាចប្រើអាជ្ញាបណ្ណរបស់អ្នកបាន។"
        }
        "Activate" => "បើកប្រើ",
        "Built for Khmer" => "បង្កើតឡើងសម្រាប់ភាសាខ្មែរ",
        "Reset to {}" => "កំណត់ឡើងវិញទៅ {}",
        "On this computer" => "មានក្នុងម៉ាស៊ីននេះ",
        "On this computer · not tested by SOOR" => "មានក្នុងម៉ាស៊ីននេះ · សូរ មិនទាន់បានសាកល្បង",
        "Couldn't prepare this model" => "មិនអាចរៀបចំម៉ូដែលនេះបានទេ",
        "Checking…" => "កំពុងពិនិត្យ…",
        "Downloading… {}%" => "កំពុងទាញយក… {}%",
        "{} download" => "ទំហំទាញយក {}",
        "Parakeet Unified English" => "ប៉ារ៉ាគីត សម្រាប់ភាសាអង់គ្លេស",
        "Parakeet v3" => "ប៉ារ៉ាគីត ជំនាន់ទី៣",
        "Whisper Small" => "វីស្ពើរ ទំហំតូច",
        "SOOR Khmer" | "Soor Khmer" => "សូរ ភាសាខ្មែរ",
        "SOOR Voice Enhancement" => "បង្កើនភាពច្បាស់នៃសំឡេង",
        "Reduce steady background noise for local Khmer and English dictation." => {
            "កាត់បន្ថយសំឡេងរំខានជាប្រចាំ ពេលបម្លែងសម្ដីខ្មែរ និងអង់គ្លេសជាអក្សរលើម៉ាស៊ីន។"
        }
        "Include system audio" => "បញ្ចូលសំឡេងប្រព័ន្ធ (Background Audio)",
        "Mix audio playing on your Mac (such as a video or call) into dictation while holding the shortcut." => {
            "លាយសំឡេងដែលកំពុងចាក់លើ Mac (ដូចជាវីដេអូ ឬការហៅ) ចូលក្នុងការបម្លែងសម្ដី ពេលហូលប៊ូតុងកាត់ជាប់។"
        }
        "SOOR Signature" => "SOOR Signature",
        "SOOR sends Khmer speech to Google for transcription. If Google is unavailable, SOOR works on your device." => {
            "សូរផ្ញើសំឡេងខ្មែរទៅ Google ដើម្បីបម្លែងជាអក្សរ។ បើភ្ជាប់មិនបាន សូរនឹងបម្លែងលើម៉ាស៊ីនរបស់អ្នក។"
        }
        "Sign in" => "ចូលគណនី",
        "Review access" => "ពិនិត្យសិទ្ធិ",
        "Finish setting up SOOR Signature" => "បញ្ចប់ការដំឡើង SOOR Signature",
        "Local dictation is available in the meantime." => "អ្នកនៅតែអាចនិយាយដើម្បីបញ្ចូលអត្ថបទលើម៉ាស៊ីនបាន។",
        "Could not open setup. Local dictation is still available." => {
            "មិនអាចបើកការដំឡើងបានទេ។ អ្នកនៅតែអាចនិយាយដើម្បីបញ្ចូលអត្ថបទលើម៉ាស៊ីនបាន។"
        }
        "English" => "អង់គ្លេស",
        "Japanese" => "ជប៉ុន",
        "French" => "បារាំង",
        "The download stopped." => "ការទាញយកបានផ្អាក។ សូមពិនិត្យការតភ្ជាប់អ៊ីនធឺណិត រួចសាកម្ដងទៀត។",
        "Dictation won't work until you add a model with Add model file… in Settings." => {
            "សូមបន្ថែមឯកសារម៉ូដែលក្នុងការកំណត់ មុននឹងចាប់ផ្ដើមនិយាយ។"
        }
        "Hold {} and say a sentence…" => "ចុច {} ឱ្យជាប់ រួចនិយាយមួយឃ្លា…",
        "Tap {} and say a sentence…" => "ចុច {} ម្ដង រួចនិយាយមួយឃ្លា…",
        "Make it work everywhere" => "ប្រើ សូរ ក្នុងគ្រប់កម្មវិធី",
        "Turn on “Let desktop apps access your microphone” in Windows Settings." => {
            "អនុញ្ញាតឱ្យកម្មវិធីប្រើមីក្រូហ្វូនក្នុងការកំណត់ប្រព័ន្ធ។"
        }
        "An older SOOR entry can keep this off" => "សូមលុប សូរ ជំនាន់ចាស់ចេញពីបញ្ជីនេះ។",
        "Click the Privacy & Security notification, or add SOOR with +" => {
            "ចុចលើការជូនដំណឹង ឬចុច + ដើម្បីបន្ថែម សូរ។"
        }
        "Windows has the microphone turned off for desktop apps." => "ប្រព័ន្ធបានបិទមីក្រូហ្វូនសម្រាប់កម្មវិធី។",
        "Quit and reopen SOOR to finish setup. macOS applies some permissions only after a restart." => {
            "សូមបិទនិងបើក សូរ ឡើងវិញ ដើម្បីឱ្យការអនុញ្ញាតមានប្រសិទ្ធភាព។"
        }
        "Without it, SOOR copies your words and you press Ctrl+V." => {
            "បើមិនអនុញ្ញាតទេ អ្នកត្រូវបិទភ្ជាប់អត្ថបទដោយខ្លួនឯង។"
        }
        "SOOR only sends the paste keystroke. It never sees your screen." => {
            "សូរ ប្រើតែផ្លូវកាត់សម្រាប់បិទភ្ជាប់ ដោយមិនមើលអេក្រង់របស់អ្នកឡើយ។"
        }
        "SOOR needs this to type your words into your apps. Your desktop asks once, and may call it remote desktop." => {
            "សូមអនុញ្ញាតឱ្យ សូរ បញ្ចូលអត្ថបទទៅក្នុងកម្មវិធីរបស់អ្នក។"
        }
        "Still grey? Fix it" => "ដោះស្រាយបញ្ហា",
        "Needs a restart" => "ត្រូវបើកឡើងវិញ",
        "SOOR's shortcut didn't start." => "ផ្លូវកាត់មិនដំណើរការទេ។",
        "That didn't work. Try again." => "សូមសាកល្បងម្ដងទៀត។",
        "It'll be there before your coffee is." => "សូរ នឹងបើកដោយស្វ័យប្រវត្តិ។",
        "Open it again from your app launcher" => "បើកម្ដងទៀតពីបញ្ជីកម្មវិធី",
        "SOOR opens when your Mac starts." | "SOOR opens when your computer starts." => {
            "សូរ បើកពេលចាប់ផ្ដើមម៉ាស៊ីន។"
        }
        "It's tiny. It naps in the background until you tap the key." => {
            "ចុចគ្រាប់ចុចម្ដង ដើម្បីចាប់ផ្ដើមនិយាយ។"
        }
        "It's tiny. It naps in the background until you hold the key." => {
            "ចុចគ្រាប់ចុចឱ្យជាប់ ដើម្បីចាប់ផ្ដើមនិយាយ។"
        }
        "Allow in Login Items" => "អនុញ្ញាតឱ្យបើកស្វ័យប្រវត្តិ",
        "macOS wants your OK first. It's very protective."
        | "Windows wants your OK in Startup Apps first." => "សូមអនុញ្ញាតក្នុងការកំណត់ប្រព័ន្ធជាមុន។",
        "System & App Protection Override" => "សិទ្ធិគ្រប់គ្រងប្រព័ន្ធនិងកម្មវិធី",
        "Device Control and Data Access" => "ការគ្រប់គ្រងឧបករណ៍និងទិន្នន័យ",
        "Settings" => "ការកំណត់",
        "Settings…" => "ការកំណត់…",
        "General" => "ទូទៅ",
        "Basics" => "មូលដ្ឋាន",
        "Output" => "លទ្ធផល",
        "History" => "ប្រវត្តិ",
        "Meetings" => "កិច្ចប្រជុំ",
        "Annotate" | "Annotations" => "កំណត់ចំណាំ",
        "Labs" => "មុខងារសាកល្បង",
        "Help" => "ជំនួយ",
        "About SOOR" => "អំពី សូរ",
        "Quit SOOR" => "បិទ សូរ",
        "Pause SOOR" => "ផ្អាក សូរ",
        "Resume SOOR" => "បន្តប្រើ សូរ",
        "Open SOOR" => "បើក សូរ",
        "Open settings" | "Open Settings" => "បើកការកំណត់",
        "Open System Settings" => "បើកការកំណត់ប្រព័ន្ធ",
        "App language" | "Interface language" => "ភាសាកម្មវិធី",
        "Language" => "ភាសា",
        "System" => "តាមប្រព័ន្ធ",
        "Khmer" => "ខ្មែរ",
        "Dictation language" => "ភាសាសម្រាប់បញ្ចូលសំឡេង",
        "Dictation" => "ការនិយាយបញ្ចូលអត្ថបទ",
        "Dictation shortcut" | "Khmer shortcut" => "ផ្លូវកាត់សម្រាប់ភាសាខ្មែរ",
        "Second dictation shortcut" | "English shortcut" => "ផ្លូវកាត់សម្រាប់ភាសាអង់គ្លេស",
        "Shortcut" => "ផ្លូវកាត់",
        "Shortcuts" => "ផ្លូវកាត់",
        "Change shortcut" => "ប្ដូរផ្លូវកាត់",
        "Shortcut mode" => "របៀបប្រើផ្លូវកាត់",
        "Hold" => "ចុចឱ្យជាប់",
        "Tap" => "ចុចម្ដង",
        "Double-tap" => "ចុចពីរដង",
        "Hold or double-tap" => "ចុចឱ្យជាប់ ឬចុចពីរដង",
        "Hold to talk, let go to paste" => "ចុចឱ្យជាប់ដើម្បីនិយាយ រួចលែងដើម្បីបិទភ្ជាប់",
        "Tap to talk hands-free, tap again to paste" => "ចុចម្ដងដើម្បីនិយាយ រួចចុចម្ដងទៀតដើម្បីបិទភ្ជាប់",
        "Hold to talk, or double-tap to talk hands-free" => {
            "ចុចឱ្យជាប់ដើម្បីនិយាយ ឬចុចពីរដងដើម្បីនិយាយដោយមិនបាច់ចុចជាប់"
        }
        "Speech model" | "speech model" => "ម៉ូដែលសម្គាល់សំឡេង",
        "Speech models" | "Models" => "ម៉ូដែលសំឡេង",
        "Manage models" => "គ្រប់គ្រងម៉ូដែល",
        "Choose a speech model" => "ជ្រើសម៉ូដែលសម្គាល់សំឡេង",
        "Add model file…" | "Use a model file…" => "បន្ថែមឯកសារម៉ូដែល…",
        "Recommended" => "ណែនាំ",
        "Speech engine" => "ម៉ាស៊ីនសម្គាល់សំឡេង",
        "Cloud bilingual speech" => "សម្គាល់សំឡេងពីរភាសាតាមអ៊ីនធឺណិត",
        "Send Khmer dictation to ElevenLabs" => "ផ្ញើសំឡេងខ្មែរទៅ ElevenLabs",
        "Smart Bilingual Cleanup" => "កែសម្រួលអត្ថបទពីរភាសាដោយស្វ័យប្រវត្តិ",
        "Tidy up Khmer and English text" => "កែសម្រួលអត្ថបទខ្មែរ និងអង់គ្លេស",
        "Cloud API" => "API តាមអ៊ីនធឺណិត",
        "Send transcript text to your HTTPS provider." => "ផ្ញើអត្ថបទទៅសេវា HTTPS ដែលអ្នកបានជ្រើសរើស។",
        "Local OpenAI-compatible server on this device." => "ម៉ាស៊ីនមេក្នុងឧបករណ៍នេះដែលគាំទ្រ OpenAI API។",
        "Base URL" => "អាសយដ្ឋានមូលដ្ឋាន",
        "Cleanup model" => "ម៉ូដែលកែអត្ថបទ",
        "Timeout (1–10000 ms)" => "ពេលរង់ចាំ (១–១០០០០ ms)",
        "ElevenLabs API key" => "សោ API របស់ ElevenLabs",
        "Cleanup API key" => "សោ API សម្រាប់កែអត្ថបទ",
        "Paste key" => "បិទភ្ជាប់សោ",
        "Edit" => "កែប្រែ",
        "Remove" => "ដកចេញ",
        "Key saved on this device." => "បានរក្សាទុកសោក្នុងឧបករណ៍នេះ។",
        "Key removed." => "បានដកសោចេញ។",
        "Could not save key." => "មិនអាចរក្សាទុកសោបានទេ។",
        "Could not remove key." => "មិនអាចដកសោចេញបានទេ។",
        "Check the value and try again." => "សូមពិនិត្យតម្លៃ រួចព្យាយាមម្ដងទៀត។",
        "Microphone key alone" => "ប្រើតែគ្រាប់ចុចមីក្រូហ្វូន",
        "SOOR Microphone" => "មីក្រូហ្វូន SOOR",
        "Keep mic open after dictating" => "រក្សាមីក្រូហ្វូនឱ្យបើកក្រោយនិយាយ",
        "Mute the microphone while recording" => "បិទសំឡេងមីក្រូហ្វូនពេលថត",
        "Keep Bluetooth microphone warm" => "រក្សាមីក្រូហ្វូន Bluetooth ឱ្យរួចរាល់",
        "Pick the microphone from the CLI" => "ជ្រើសមីក្រូហ្វូនតាមពាក្យបញ្ជា",
        "Backup microphone" => "មីក្រូហ្វូនបម្រុង",
        "AirPods direct microphone" => "មីក្រូហ្វូន AirPods ផ្ទាល់",
        "Use another microphone instead of Bluetooth" => "ប្រើមីក្រូហ្វូនផ្សេងជំនួស Bluetooth",
        "Microphone" => "មីក្រូហ្វូន",
        "System default" => "តាមការកំណត់ប្រព័ន្ធ",
        "Sound effects" | "Dictation sounds" => "សំឡេងជូនដំណឹង",
        "Other audio while dictating" => "សំឡេងផ្សេងពេលកំពុងនិយាយ",
        "Play when dictation starts and stops" => "បន្លឺសំឡេងពេលចាប់ផ្ដើម និងបញ្ចប់",
        "Launch at login" => "បើកស្វ័យប្រវត្តិ",
        "Open SOOR at login" | "Launches at login" => "បើក សូរ ពេលចូលប្រើម៉ាស៊ីន",
        "Show in Dock" => "បង្ហាញក្នុង Dock",
        "Appearance" => "រូបរាង",
        "Dark" => "ងងឹត",
        "Light" => "ភ្លឺ",
        "Vocabulary" => "វាក្យសព្ទ",
        "Spelling" => "អក្ខរាវិរុទ្ធ",
        "Learn from your fixes" => "រៀនពីការកែតម្រូវរបស់អ្នក",
        "Paste last" | "Paste last dictation" => "បិទភ្ជាប់អត្ថបទចុងក្រោយ",
        "Copy recent dictations" => "ចម្លងអត្ថបទថ្មីៗ",
        "Copy last dictation audio" => "ចម្លងសំឡេងចុងក្រោយ",
        "Copy last meeting transcript" => "ចម្លងអត្ថបទកិច្ចប្រជុំចុងក្រោយ",
        "Record meeting" => "ថតកិច្ចប្រជុំ",
        "Upcoming" => "នាពេលខាងមុខ",
        "No upcoming meetings" => "គ្មានកិច្ចប្រជុំគ្រោងទុកទេ",
        "Recording" | "Recording…" => "កំពុងថត…",
        "Listening" | "Listening…" => "កំពុងស្ដាប់…",
        "Transcribing" | "Transcribing…" | "Typing what you said…" => "កំពុងបម្លែងសំឡេងជាអត្ថបទ…",
        "Stop & transcribe" => "បញ្ឈប់ និងបម្លែងជាអត្ថបទ",
        "Ready" => "រួចរាល់",
        "Not recording" => "មិនកំពុងថត",
        "Paused" => "បានផ្អាក",
        "Sent to" => "បានផ្ញើទៅ",
        "Nothing here yet" => "មិនទាន់មានទិន្នន័យទេ",
        "Dictations, annotations, and captures show here." => {
            "អត្ថបទពីសំឡេង កំណត់ចំណាំ និងរូបថតអេក្រង់នឹងបង្ហាញនៅទីនេះ។"
        }
        "Show all History" => "បង្ហាញប្រវត្តិទាំងអស់",
        "All types" => "គ្រប់ប្រភេទ",
        "Dictations" => "អត្ថបទពីសំឡេង",
        "Screen recordings" => "វីដេអូថតអេក្រង់",
        "Type" => "ប្រភេទ",
        "No matching items" => "រកមិនឃើញទេ",
        "Clear dictation history" => "លុបប្រវត្តិអត្ថបទពីសំឡេង",
        "Clear dictation history…" => "លុបប្រវត្តិអត្ថបទពីសំឡេង…",
        "Delete all history" => "លុបប្រវត្តិទាំងអស់",
        "Keep history for" => "រយៈពេលរក្សាប្រវត្តិ",
        "Words" => "ចំនួនពាក្យ",
        "Words per minute" => "ពាក្យក្នុងមួយនាទី",
        "Time saved" => "ពេលវេលាដែលសន្សំបាន",
        "Today" => "ថ្ងៃនេះ",
        "Yesterday" => "ម្សិលមិញ",
        "Search" | "Search…" => "ស្វែងរក",
        "Search history" => "ស្វែងរកក្នុងប្រវត្តិ",
        "Search settings" => "ស្វែងរកការកំណត់",
        "Copy" => "ចម្លង",
        "Copied" => "បានចម្លង",
        "Paste" => "បិទភ្ជាប់",
        "Delete" => "លុប",
        "Move to Trash…" => "ផ្លាស់ទៅធុងសំរាម…",
        "Cancel" => "បោះបង់",
        "Save" => "រក្សាទុក",
        "Close" => "បិទ",
        "Open" => "បើក",
        "Stop" => "បញ្ឈប់",
        "Allow" => "អនុញ្ញាត",
        "Allowed" => "បានអនុញ្ញាត",
        "Back" => "ត្រឡប់ក្រោយ",
        "Continue" => "បន្ត",
        "Skip" => "រំលង",
        "Done" => "រួចរាល់",
        "Try again" => "សាកល្បងម្ដងទៀត",
        "Download" => "ទាញយក",
        "Downloading" | "Downloading…" => "កំពុងទាញយក…",
        "Finishing the download…" => "ជិតទាញយករួចហើយ…",
        "Adding model…" => "កំពុងបន្ថែមម៉ូដែល…",
        "Talk instead of typing" => "និយាយដើម្បីសរសេរ",
        "Hold a key and talk. SOOR types it wherever your cursor is." => {
            "ចុចគ្រាប់ចុចឱ្យជាប់ ហើយនិយាយ។ សូរនឹងសរសេរនៅត្រង់ទស្សន៍ទ្រនិចរបស់អ្នក។"
        }
        "It types wherever your cursor is, in any app." => "សូរសរសេរនៅត្រង់ទស្សន៍ទ្រនិច ក្នុងគ្រប់កម្មវិធី។",
        "Setting up SOOR" => "កំពុងរៀបចំ សូរ",
        "Almost ready" => "ជិតរួចរាល់ហើយ",
        "Let SOOR hear you" => "អនុញ្ញាតឱ្យ សូរ ស្ដាប់អ្នក",
        "Let SOOR paste for you" => "អនុញ្ញាតឱ្យ សូរ បិទភ្ជាប់អត្ថបទ",
        "Let SOOR hear you and type for you" => "អនុញ្ញាតឱ្យ សូរ ស្ដាប់ និងសរសេរជូនអ្នក",
        "Let SOOR notice your shortcut and type your words in any app." => {
            "អនុញ្ញាតឱ្យ សូរ ស្គាល់ផ្លូវកាត់ និងសរសេរក្នុងគ្រប់កម្មវិធី។"
        }
        "Paste into apps" => "បិទភ្ជាប់ក្នុងកម្មវិធី",
        "SOOR listens only while you hold your shortcut." => "សូរស្ដាប់តែពេលអ្នកចុចផ្លូវកាត់ជាប់ប៉ុណ្ណោះ។",
        "SOOR starts listening once the speech model has downloaded." => {
            "សូរអាចស្ដាប់បាន បន្ទាប់ពីទាញយកម៉ូដែលរួច។"
        }
        "Reopen SOOR" => "បើក សូរ ឡើងវិញ",
        "Restart SOOR" => "ចាប់ផ្ដើម សូរ ឡើងវិញ",
        "Continue without a model" => "បន្តដោយគ្មានម៉ូដែល",
        "Getting SOOR ready to listen…" => "កំពុងរៀបចំ សូរ ដើម្បីស្ដាប់…",
        "Hold {keys} anywhere, then talk." | "Hold {keys} and say anything." => {
            "ចុច {keys} ឱ្យជាប់ រួចនិយាយ។"
        }
        "Tap {keys} anywhere, then talk." | "Tap {keys} and say anything." => {
            "ចុច {keys} ម្ដង រួចនិយាយ។"
        }
        "Hold {keys} to answer" => "ចុច {keys} ឱ្យជាប់ដើម្បីឆ្លើយ",
        "Tap {keys} to start" => "ចុច {keys} ដើម្បីចាប់ផ្ដើម",
        "Say anything…" => "សូមនិយាយ…",
        "Keep holding the shortcut while you talk, then let go." => {
            "ចុចផ្លូវកាត់ឱ្យជាប់ពេលនិយាយ រួចលែងនៅពេលនិយាយចប់។"
        }
        "SOOR didn't hear any words. Try again a little louder." => {
            "សូរស្ដាប់មិនឮទេ។ សូមនិយាយឱ្យឮជាងនេះបន្តិច។"
        }
        "Your shortcut" => "ផ្លូវកាត់របស់អ្នក",
        "Your turn" => "ដល់វេនអ្នកហើយ",
        "SOOR is ready" => "សូរ រួចរាល់ហើយ",
        "Start using SOOR" => "ចាប់ផ្ដើមប្រើ សូរ",
        "Open SOOR when your Mac starts?" | "Open SOOR when your computer starts?" => {
            "បើក សូរ ពេលចាប់ផ្ដើមម៉ាស៊ីនឬ?"
        }
        "Voice Filter" | "Voice filter" => "តម្រងសំឡេង",
        "What's new" => "មុខងារថ្មីៗ",
        "Shortcut side" => "ជ្រុងគ្រាប់ចុច",
        "Either" => "ឆ្វេង ឬស្ដាំ",
        "Left" => "ឆ្វេង",
        "Right" => "ស្ដាំ",
        "Both" => "ទាំងពីរ",
        "Audio" => "សំឡេង",
        "Pasting" => "ការបិទភ្ជាប់",
        "Application" => "កម្មវិធី",
        "Recording indicator" => "សញ្ញាបង្ហាញការថត",
        "Prefer the Mac's mic over AirPods" => "ប្រើមីក្រូហ្វូន Mac ជាមុនសិន",
        "Prefer another mic over Bluetooth" => "ផ្ដល់អាទិភាពដល់មីក្រូហ្វូនផ្សេង",
        "Keeps AirPods and other headsets out of call-quality audio" => {
            "រក្សាគុណភាពសំឡេង AirPods និងកាសផ្សេងៗ"
        }
        "Turn off the mic when not dictating" => "បិទមីក្រូហ្វូនពេលមិននិយាយ",
        "The mic stays ready so dictation starts instantly. Your system shows it in use." => {
            "មីក្រូហ្វូនត្រៀមជានិច្ច ដូច្នេះប្រព័ន្ធបង្ហាញថាវាកំពុងប្រើ។"
        }
        "Off" => "បិទ",
        "On" => "បើក",
        "SOOR always stays in the menu bar" => "សូរតែងតែមាននៅរបារម៉ឺនុយ",
        "Names and terms SOOR should spell your way" => "ឈ្មោះ និងពាក្យដែលអ្នកចង់ឱ្យ សូរ សរសេរតាម",
        "Lives quietly in your menu bar" => "សូរ នៅរបារម៉ឺនុយរបស់អ្នក",
        "Lives quietly in your system tray" => "សូរ នៅថាសប្រព័ន្ធរបស់អ្នក",
        "It's tiny. It naps in your menu bar until you hold the key."
        | "It's tiny. It naps in your system tray until you hold the key." => {
            "ចុចគ្រាប់ចុចឱ្យជាប់ ដើម្បីចាប់ផ្ដើមនិយាយ។"
        }
        "It's tiny. It naps in your menu bar until you tap the key."
        | "It's tiny. It naps in your system tray until you tap the key." => {
            "ចុចគ្រាប់ចុចម្ដង ដើម្បីចាប់ផ្ដើមនិយាយ។"
        }
        "macOS shows the mic as on because SOOR keeps it warm, so dictation starts instantly." => {
            "ប្រព័ន្ធបង្ហាញថាមីក្រូហ្វូនបើក ព្រោះ សូរ ត្រៀមទទួលសំឡេងភ្លាមៗ។"
        }
        "It only records while you hold {}." => "សូរ ថតតែពេលអ្នកចុច {} ជាប់ប៉ុណ្ណោះ។",
        "Use the Mac's microphone instead of Bluetooth" => "ប្រើមីក្រូហ្វូនរបស់ Mac ជំនួស Bluetooth",
        "While dictating" => "ពេលនិយាយបញ្ចូលអត្ថបទ",
        "Do nothing" => "រក្សាដដែល",
        "None" => "គ្មាន",
        "Dictation runs on this computer by default. Cloud mode is optional." => {
            "សូរ បម្លែងសំឡេងនៅលើម៉ាស៊ីននេះ។ អ្នកអាចជ្រើសប្រើសេវាអនឡាញបាន។"
        }
        "It only records after you tap {}." => "សូរ ថតតែបន្ទាប់ពីអ្នកចុច {} ប៉ុណ្ណោះ។",
        "Retention" => "រយៈពេលរក្សាទុក",
        "{done} of {total} MB" => "{done} នៃ {total} មេកាបៃ",
        "Ready the moment you press the shortcut. macOS shows the mic in use while SOOR runs; you can change that in Settings" => {
            "មីក្រូហ្វូនត្រៀមជានិច្ច។ អ្នកអាចប្ដូរវានៅក្នុងការកំណត់។"
        }
        "Ready the moment you press the shortcut" => "ត្រៀមទទួលសំឡេងភ្លាមៗ ពេលអ្នកចុចផ្លូវកាត់",
        "Switch on SOOR in System Settings" => "បើក សូរ ក្នុងការកំណត់ប្រព័ន្ធ",
        "Opens only while you dictate" => "បើកតែពេលអ្នកនិយាយបញ្ចូលអត្ថបទ",
        "Accessibility" => "មុខងារងាយស្រួលប្រើ",
        "Turns on when SOOR restarts" => "បើកពេល សូរ ចាប់ផ្ដើមឡើងវិញ",
        "Notices the shortcut and pastes your words" => "ស្គាល់ផ្លូវកាត់ និងបិទភ្ជាប់អត្ថបទជូនអ្នក",
        "SOOR found speech models already on this computer." => "សូរ បានរកឃើញម៉ូដែលសម្គាល់សំឡេងក្នុងម៉ាស៊ីននេះ។",
        "Finishing the speech model so SOOR can hear you." => "សូរ កំពុងរៀបចំម៉ូដែលសម្គាល់សំឡេង។",
        "Without SOOR" => "ពេលវាយអត្ថបទ",
        "With SOOR" => "ពេលប្រើ សូរ",
        "That's SOOR" => "នេះគឺ សូរ",
        "Skills" => "ជំនាញ",
        "Permissions needed" => "ត្រូវការសិទ្ធិអនុញ្ញាត",
        "SOOR cannot record dictation until microphone access is restored." => {
            "សូរ មិនអាចថតសំឡេងបានទេ រហូតដល់មានសិទ្ធិប្រើមីក្រូហ្វូន។"
        }
        "SOOR cannot recognize the dictation shortcut or paste into other apps." => {
            "សូរ មិនអាចស្គាល់ផ្លូវកាត់ ឬបិទភ្ជាប់អត្ថបទទៅកម្មវិធីផ្សេងបានទេ។"
        }
        "Google account" => "គណនី Google",
        "Sign out" => "ចាកចេញ",
        "Sign in with Google" => "ចូលជាមួយ Google",
        "SOOR · Ready" => "សូរ · ត្រៀមខ្លួនរួចរាល់",
        "SOOR · Action needed" => "សូរ · ត្រូវការការអនុញ្ញាត",
        "Speech engine · SOOR Signature" => "ម៉ាស៊ីនបម្លែងសំឡេង · SOOR Signature",
        "Speech engine · Cloud Scribe" => "ម៉ាស៊ីនបម្លែងសំឡេង · Cloud Scribe",
        "Speech engine · Local Khmer" => "ម៉ាស៊ីនបម្លែងសំឡេង · Local Khmer",
        "Speech engine · Hybrid Offline" => "ម៉ាស៊ីនបម្លែងសំឡេង · Hybrid Offline",
        "Khmer speech engine" => "ម៉ាស៊ីនសំឡេងខ្មែរ",
        "Offline" => "លើម៉ាស៊ីន",
        "Built for Khmer and English on this device" => "បង្កើតសម្រាប់ភាសាខ្មែរ និងអង់គ្លេសលើម៉ាស៊ីនផ្ទាល់",
        "Practice dictation" => "ហាត់សាកល្បងនិយាយ",
        "SOOR is recording from another sound card, not this microphone. Install pipewire-alsa, then restart SOOR." => {
            "SOOR កំពុងថតពីកាតសំឡេងផ្សេង មិនមែនមីក្រូហ្វូននេះទេ។ សូមដំឡើង pipewire-alsa រួចបើក SOOR ឡើងវិញ។"
        }
        _ => source,
    }
}

#[cfg(test)]
mod tests {
    use crate::desktop::i18n::{apply, khmer_setup, tr};
    #[test]
    fn khmer_setup_preserves_the_users_interface_language() {
        apply(Some("en"));
        khmer_setup(|| {
            for key in [
                "Setting up SOOR",
                "Continue",
                "Microphone",
                "Your turn",
                "Start using SOOR",
                "On this computer",
                "Make it work everywhere",
            ] {
                assert!(tr(key).chars().any(|c| ('ក'..='៿').contains(&c)), "{key}");
            }
            khmer_setup(|| assert_eq!(tr("English"), "អង់គ្លេស"));
            assert_eq!(tr("Khmer"), "ខ្មែរ");
        });
        assert_eq!(tr("Continue"), "Continue");
    }
}
