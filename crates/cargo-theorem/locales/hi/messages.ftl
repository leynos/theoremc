# Messages for `cargo theorem` in the `hi` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = बाहरी रैपर, जो बाहरी उपआदेशों के तर्कों के लिए Cargo की परिपाटी का पालन करता है
cargo-theorem-theorem-about = theoremc का Cargo में एकीकृत आदेश मूल
cargo-theorem-theorem-context-about = एजेंटों के लिए संक्षिप्त, संस्करणयुक्त आदेश संदर्भ निर्गत करें

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = पसंदीदा रंग नीति: `auto`, `always` या `never`
cargo-theorem-theorem-args-emoji-help = पसंदीदा इमोजी नीति: `auto`, `always` या `never`
cargo-theorem-theorem-args-progress-help = पसंदीदा प्रगति प्रदर्शन: `auto`, `always` या `never`
cargo-theorem-theorem-args-accessibility-help = पसंदीदा सुगम्यता नीति: `auto`, `on` या `off`
cargo-theorem-theorem-args-width-help = पसंदीदा टर्मिनल चौड़ाई; मान न होने पर रेंडरर का डिफ़ॉल्ट उपयोग होता है
cargo-theorem-theorem-args-locale-help = मानव-पठनीय आदेश निर्गम के लिए अनुरोधित लोकेल
cargo-theorem-theorem-args-config_path-help = स्पष्ट विन्यास पथ, जिसे विलयित अनुप्रयोग सेटिंग्स से बाहर रखा जाता है
cargo-theorem-theorem-args-quiet-help = गैर-ज़रूरी मानव-पठनीय निर्गम को दबाएँ
cargo-theorem-theorem-args-verbose-help = मानव-पठनीय निर्गम में निदान विवरण बढ़ाएँ
cargo-theorem-theorem-args-no_input-help = अंतःक्रिया का समर्थन करने वाले आदेशों के लिए प्रॉम्प्ट अक्षम करें
cargo-theorem-theorem-args-plain-help = मानव-पठनीय निर्गम के सजावटी तत्व अक्षम करें
cargo-theorem-theorem-args-no_pager-help = मानव-पठनीय निर्गम की पेजिंग अक्षम करें
cargo-theorem-theorem-args-profile-help = कोई नामित विन्यास प्रोफ़ाइल चुनें

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = मशीन-पठनीय एजेंट संदर्भ दस्तावेज़ निर्गत करें

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = आवश्यक तर्क अनुपस्थित है: { $argument }
clap-error-unknown-argument = अज्ञात तर्क: { $argument }
clap-error-invalid-value = { $argument } के लिए अमान्य मान: { $value }
clap-error-missing-subcommand = उपआदेश अनुपस्थित है। उपलब्ध विकल्प: { $valid_subcommands }
