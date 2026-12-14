use super::L10nKey;

pub fn translate_ja(key: L10nKey) -> Option<&'static str> {
    Some(match key {
        L10nKey::SettingsNoMatchesShort => "一致なし",
        L10nKey::SettingsModifiedTitle => "変更済み",
        L10nKey::SettingsMatchCount => "{count} 件",
        L10nKey::SettingsNothingModified => "すべて既定値のままです",
        L10nKey::SettingsKeyThen => "次に",
        L10nKey::SettingsStartupRestore => "起動と復元",
        L10nKey::SettingsSettingsFile => "設定ファイル",
        L10nKey::SettingsReveal => "表示",
        L10nKey::SettingsThemeModeSystem => "システム",
        L10nKey::SettingsThemeModeSystemDesc => {
            "システムに合わせて、ライトとダークのテーマを切り替えます。"
        }
        L10nKey::SettingsThemeModeLightDesc => "常にライトテーマを使います。",
        L10nKey::SettingsThemeModeDarkDesc => "常にダークテーマを使います。",
        L10nKey::SettingsThemeSlotLightDesc => "システムがライトモードのときに使います。",
        L10nKey::SettingsThemeSlotDarkDesc => "システムがダークモードのときに使います。",
        L10nKey::SettingsThemeSlotDesc => "ターミナルとインターフェースのテーマ。",
        L10nKey::SettingsLightThemeLabel => "ライトテーマ",
        L10nKey::SettingsDarkThemeLabel => "ダークテーマ",
        L10nKey::SettingsNoThemesMatch => "一致するテーマがありません",
        L10nKey::SettingsRestoreChanged => "変更した {count} 件を戻す",
        L10nKey::SettingsShortcutsHint => {
            "ショートカットをクリックして新しいキーを押します。続けて別の組み合わせを押すとシーケンスになります。Esc で取消、⌫ で解除。"
        }
        L10nKey::SettingsShortcutsHintTmux => {
            "tmux プリセット：ペインとタブの操作はプレフィックスキーを使います。クリックで変更、Esc で取消、⌫ で解除。"
        }
        L10nKey::SettingsShortcutConflict => {
            "{keys} は「{action}」で使われています。置き換えるとそちらから外れます。"
        }
        L10nKey::SettingsReplace => "置き換え",
        L10nKey::SettingsNoActionsMatch => "「{query}」に一致する操作はありません",
        L10nKey::SettingsSearchShortcuts => "操作またはキーを検索",
        L10nKey::SettingsHostsDesc => {
            "最近使ったホスト。検索すると保存済みのすべてのホストを探せます。"
        }
        L10nKey::SettingsAddHost => "ホストを追加",
        L10nKey::SettingsNoHostsMatch => "「{query}」に一致するホストはありません",
        L10nKey::SettingsHostsFromFiles => "{files} か所から {count} 台のホスト",
        L10nKey::SettingsMoreHosts => "ほかに {count} 台のホスト",
        L10nKey::SettingsShowRecentOnly => "最近のみ表示",
        L10nKey::SettingsShowAll => "すべて表示",
        L10nKey::SettingsUnsaved => "未保存",
        L10nKey::SettingsNever => "未使用",
        L10nKey::SettingsDefinedIn => "定義元",
        L10nKey::SettingsConnectInNewTab => "新しいタブで接続",
        L10nKey::SettingsCopied => "コピーしました",
        L10nKey::SettingsCopySshCommand => "ssh コマンドをコピー",
        L10nKey::SettingsStoredInTty7 => "tty7 の設定に保存",
        L10nKey::SettingsClickAgainToRemove => "もう一度クリックで削除",
        L10nKey::SettingsRemoveHost => "ホストを削除",
        L10nKey::SettingsEditHost => "編集",
        L10nKey::SettingsLive => "接続中",
        L10nKey::SettingsPressKeysShort => "キーを押してください…",
        L10nKey::SettingsNavGeneral => "一般",
        L10nKey::SettingsEditShortcuts => "ショートカットを編集…",
        L10nKey::SettingsModifiedOnly => "変更済みのみ",
        L10nKey::SettingsModified => "変更済み",
        L10nKey::SettingsSearchResults => "検索結果",
        L10nKey::SettingsOpenSetting => "設定を開く",
        L10nKey::SettingsNoModified => "この条件に一致する変更済みの設定はありません。",
        L10nKey::SettingsTerminalFontGroup => "ターミナルの文字",
        L10nKey::SettingsInterfaceFontGroup => "インターフェイスの文字",
        L10nKey::SettingsUnsavedTitle => "移動する前に変更を保存しますか？",
        L10nKey::SettingsUnsavedBody => "変更を保存、破棄、または編集を続けられます。",
        L10nKey::SettingsSaveChanges => "変更を保存",
        L10nKey::SettingsThemeDraft => "テーマの変更は保存するまでプレビューされます。",
        L10nKey::SettingsSaveError => "変更を保存できませんでした：{error}",
        L10nKey::SettingsRetrySave => "保存を再試行",

        L10nKey::SearchTabs => "タブを検索…",
        L10nKey::SearchFiles => "ファイルを検索…",
        L10nKey::PanelSearchWholeWord => "単語単位で検索",
        L10nKey::PanelSearchIdle => "次のフォルダー内のすべてのファイルの内容を検索します：",
        L10nKey::PanelSearchNoFolder => "検索するフォルダーがありません",
        L10nKey::PanelSearchNoFolderHint => "アクティブなタブのプロジェクト内を検索します。",
        L10nKey::PanelSearchSshPane => "SSH ペインのファイルの内容は検索できません",
        L10nKey::PanelSearchSshPaneHint => {
            "ホストをリモートワークスペースとして開くと検索できます。ファイルタブで閲覧することもできます。"
        }
        L10nKey::PanelSearchSearching => "検索中…",
        L10nKey::PanelSearchNoMatches => "「{query}」の結果はありません",
        L10nKey::PanelSearchBadPattern => "正規表現が正しくありません: {e}",
        L10nKey::PanelSearchServerTooOld => {
            "このマシンの tty7-server は古いため、ファイルの内容を検索できません"
        }
        L10nKey::PanelSearchServerTooOldHint => {
            "検索を使うには、そのホストのサーバーを更新してください。"
        }
        L10nKey::PanelSearchFailed => "検索に失敗しました: {e}",
        L10nKey::PanelSearchResultCount => "{count} 件",
        L10nKey::PanelSearchFileCount => "{count} 個のファイル",
        L10nKey::PanelSearchTruncated => {
            "一致した結果の一部だけを表示しています。検索条件を絞り込むと残りを確認できます。"
        }
        L10nKey::PanelSearchLineTooltip => "{line} 行目、{column} 列目",
        L10nKey::PanelSearchHostGone => "このプロジェクトがあるマシンに接続されていません",
        L10nKey::SearchSettings => "設定を検索…",
        L10nKey::FilterHosts => "ホストを絞り込み…",
        L10nKey::SearchTheme => "検索…",
        L10nKey::SearchTabAll => "すべて",
        L10nKey::SearchTabActions => "コマンド",
        L10nKey::SearchTabTerminals => "ターミナル",
        L10nKey::SearchTabHosts => "ホスト",
        L10nKey::SearchTabSymbols => "シンボル",
        L10nKey::SearchPlaceholderAll => "ファイル、アクション、ターミナル、ホストを検索…",
        L10nKey::SearchPlaceholderActions => "コマンドを検索…",
        L10nKey::SearchPlaceholderTerminals => "開いているタブ、シェルを検索…",
        L10nKey::SearchPlaceholderHosts => "ホストを検索、または user@host を入力して接続…",
        L10nKey::SearchPlaceholderSymbols => "このファイル内のシンボルへ移動…",
        L10nKey::SearchSymbolsNone => "このファイルにシンボルはありません",
        L10nKey::SearchSymbolsNoneHint => {
            "Rust、Go、Python、JavaScript、TypeScript、C、C++、Java、Ruby、シェル、Markdown のシンボルを一覧できます。"
        }
        L10nKey::SearchTabFiles => "ファイル",
        L10nKey::SearchPlaceholderFiles => "名前でファイルに移動（:行番号 でその行へ）…",
        L10nKey::SearchFilesNoRoots => "検索するプロジェクトがありません",
        L10nKey::SearchFilesNoRootsHint => {
            "ファイルはターミナルのいるプロジェクトから探します。プロジェクトに cd すると検索できます。"
        }
        L10nKey::SearchFilesIndexing => "ファイルをインデックス中…",
        L10nKey::SearchFilesFailed => "このプロジェクトのファイルを一覧できませんでした。",
        L10nKey::SearchFilesGoToLine => "{line} 行目",
        L10nKey::SearchFilesCapped => {
            "大きなプロジェクトのため、最初の {count} 件のファイルのみ検索します"
        }
        L10nKey::CmdGoToFile => "ファイルに移動…",
        L10nKey::SearchMoreIn => "{tab} にさらに {count} 件",
        L10nKey::SearchNoResults => "結果がありません",
        L10nKey::SearchSectionNewTerminal => "新しいターミナル",
        L10nKey::SearchWorkspacesAndMachines => "ワークスペース、タブ、マシンを検索…",
        L10nKey::SearchFind => "検索…",
        L10nKey::SearchMatchCase => "大文字と小文字を区別",
        L10nKey::SearchUseRegex => "正規表現を使用",
        L10nKey::NewFolderName => "新しいフォルダ名",
        L10nKey::NewFileName => "新しいファイル名",
        L10nKey::HomeNewTab => "新規タブ",
        L10nKey::HomeReopenClosedTab => "閉じたタブをもう一度開く",
        L10nKey::HomeSwitchWorkspace => "ワークスペースを切り替える…",
        L10nKey::HomeSearchEverywhere => "どこでも検索…",
        L10nKey::HomeSplitRight => "右に分割",
        L10nKey::HomeSplitDown => "下に分割",
        L10nKey::HomeSettings => "設定…",
        L10nKey::Reconnect => "再接続",
        L10nKey::None => "なし",
        L10nKey::Delete => "削除",
        L10nKey::ConnectSshHint => "SSH で接続するには user@host を入力してください",
        L10nKey::EditHint => "編集",
        L10nKey::OpenFileFromTree => "ファイルツリーからファイルを開く",
        L10nKey::TreeDirLoading => "読み込み中…",
        L10nKey::TreeDirEmpty => "空",
        L10nKey::TreeDirHiddenOnly => "隠しファイルのみ",
        L10nKey::TreeDirShowHidden => "表示",
        L10nKey::TreeDirUnreadable => "読み取れません",
        L10nKey::TreeSearchCapped => "最初の {n} 件のみ",
        L10nKey::TreeSearchFailed => "検索に失敗しました",
        L10nKey::TreeRetry => "再試行",
        L10nKey::FileChangedOnDisk => "ディスク上でファイルが変更されました",
        L10nKey::Reload => "再読み込み",
        L10nKey::KeepMine => "自分の変更を保持",
        L10nKey::Dismiss => "閉じる",
        L10nKey::StoredPasswordRejected => {
            "保存されたパスワードが拒否されました。新しいパスワードを入力してください"
        }
        L10nKey::StoredPassphraseRejected => {
            "保存されたパスフレーズではこの鍵を解除できませんでした。正しいものを入力してください"
        }
        L10nKey::Trust => "信頼する",
        L10nKey::Abort => "中止",
        L10nKey::HostKeyOverrideMessage => {
            "「yes」を入力すると新しいキーを上書きして信頼します。中止するには Esc を押してください"
        }
        L10nKey::Override => "上書き",
        L10nKey::RememberKeychain => "キーチェーンに保存",
        L10nKey::Cancel => "キャンセル",
        L10nKey::Close => "閉じる",
        L10nKey::QuitStopServerTitle => "tty7 を終了して tty7 server を停止しますか？",
        L10nKey::QuitStopServerBody => {
            "tty7 を終了して tty7 server を停止します。シェルで実行中のものはすべて終了します。タブとレイアウトは次回起動時に新しいシェルで開きます。（ウィンドウを閉じるだけならトレイに退避し、シェルは動き続けます）"
        }
        L10nKey::QuitAndStop => "終了して停止",
        L10nKey::CloseSshConnectionTitle => "この SSH 接続を閉じますか？",
        L10nKey::CloseSshConnectionBody => "接続中です。閉じると切断されます",
        L10nKey::ClosePaneBusyTitle => "このペインを閉じますか？",
        L10nKey::CloseTabBusyTitle => "このタブを閉じますか？",
        L10nKey::CloseIdleBody => "中のシェルも終了します。",
        L10nKey::CloseTabsTitle => "{count} 個のタブを閉じますか？",
        L10nKey::CloseTabsBody => "中のシェルもすべて終了します。",
        L10nKey::CloseBusyCommandBody => "{what} はまだ実行中です。閉じると終了します。",
        L10nKey::Keep => "保持",
        L10nKey::SettingsNavAppearance => "外観",
        L10nKey::SettingsNavTerminal => "ターミナル",
        L10nKey::SettingsNavInput => "キーボードとマウス",
        L10nKey::SettingsNavSsh => "SSH",
        L10nKey::SettingsNavKeybindings => "キーボードショートカット",
        L10nKey::SettingsNavAbout => "情報",
        L10nKey::SettingsWindowTitle => "設定",
        L10nKey::Reset => "リセット",
        L10nKey::Save => "保存",
        L10nKey::Connect => "接続",
        L10nKey::Download => "ダウンロード",
        L10nKey::Link => "リンク",
        L10nKey::SettingsThemeIntroTitle => "テーマ",
        L10nKey::SettingsFontSize => "ターミナルの文字サイズ",
        L10nKey::SettingsFontSizeDesc => "ターミナルテキストのサイズ（ポイント）",
        L10nKey::SettingsUiFontSize => "画面の文字サイズ",
        L10nKey::SettingsUiFontSizeDesc => "タブ・パネル・設定などの文字サイズ",
        L10nKey::SettingsUiFontFamily => "画面のフォント",
        L10nKey::SettingsUiFontFamilyDesc => "タブ、サイドバー、ダイアログ、設定で使うフォント",
        L10nKey::SettingsLineHeight => "行の高さ",
        L10nKey::SettingsLineHeightDesc => "フォントサイズに対する行間の倍率",
        L10nKey::SettingsFontFamily => "ターミナルのフォント",
        L10nKey::SettingsFontFamilyDesc => "システムにインストールされているフォントから選択",
        L10nKey::SettingsBoldFont => "太字フォント",
        L10nKey::SettingsBoldFontDesc => "太字の書体。デフォルトはメインから合成",
        L10nKey::SettingsItalicFont => "斜体フォント",
        L10nKey::SettingsItalicFontDesc => "斜体の書体。デフォルトはメインから合成",
        L10nKey::SettingsFontLigatures => "フォントリガチャー",
        L10nKey::SettingsFontLigaturesDesc => "ターミナルでプログラミング用リガチャーを使用",
        L10nKey::SettingsFontThicken => "ストロークを太くする",
        L10nKey::SettingsFontThickenDesc => "文字をやや太く描画します。再起動後に反映",
        L10nKey::SettingsCursor => "カーソル",
        L10nKey::SettingsCursorShape => "カーソルの形状",
        L10nKey::SettingsCursorShapeDesc => "ターミナルカーソルの描画方法",
        L10nKey::SettingsPromptCursorShape => "プロンプトのカーソル形状",
        L10nKey::SettingsPromptCursorShapeDesc => "シェルプロンプトでのカーソル",
        L10nKey::SettingsCursorBlink => "カーソルの点滅",
        L10nKey::SettingsCursorBlinkDesc => {
            "ターミナルがフォーカスされている間、カーソルを点滅させる"
        }
        L10nKey::SettingsLanguage => "言語",
        L10nKey::SettingsLanguageDesc => "tty7 の表示言語を選択します",
        L10nKey::SettingsLanguageEnglish => "English",
        L10nKey::SettingsLanguageChinese => "简体中文",
        L10nKey::SettingsLanguageJapanese => "日本語",
        L10nKey::SettingsLanguageRussian => "Русский",
        L10nKey::SettingsSearchLanguageKeywords => {
            "言語 ロケール 英語 中国語 language locale english chinese"
        }
        L10nKey::SettingsTransparency => "透明度",
        L10nKey::SettingsOpacity => "不透明度",
        L10nKey::SettingsOpacityDesc => "100% 未満ではデスクトップが透けて見えます",
        L10nKey::SettingsBlur => "背景のぼかし",
        L10nKey::SettingsBlurDesc => {
            if cfg!(target_os = "macos") {
                "半透明ウィンドウの背後にあるものをぼかす"
            } else {
                "半透明ウィンドウの背後にあるものをぼかす。対応するコンポジターが必要です（KDE Plasma は対応、GNOME と素の X11 ではウィンドウが透けるだけです）"
            }
        }
        L10nKey::SettingsBlurAutoDesc => "半透明ウィンドウの背後をぼかす。「自動」のみ",
        L10nKey::SettingsBackdrop => "背景マテリアル",
        L10nKey::SettingsBackdropDesc => "半透明ウィンドウ背後のネイティブ背景",
        L10nKey::SettingsSearchBackdropKeywords => {
            "背景 マテリアル ぼかし すりガラス material backdrop mica acrylic blur frosted window background"
        }
        L10nKey::SettingsBackdropAuto => "自動",
        L10nKey::SettingsBackdropBlur => "ぼかし",
        L10nKey::SettingsBackdropMica => "Mica",
        L10nKey::SettingsBackdropMicaAlt => "Mica Alt",
        L10nKey::SettingsBackdropAcrylic => "Acrylic",
        L10nKey::SettingsBackdropOff => "オフ",
        L10nKey::FollowTheme => "テーマに従う",
        L10nKey::SettingsDimInactivePanes => "非アクティブなペインを暗くする",
        L10nKey::SettingsDimInactivePanesDesc => "フォーカス外のペインを暗くします",
        L10nKey::SettingsAutoHideTitlebarButtons => "タイトルバーのボタンをホバー時に表示",
        L10nKey::SettingsAutoHideTitlebarButtonsDesc => {
            "新規タブやサイドバーのボタンを、ポインタがタイトルバーに乗ったときだけ表示します"
        }
        L10nKey::SettingsOpenThemesFolder => "テーマフォルダを開く",
        L10nKey::SettingsChangeThemeImage => "変更…",
        L10nKey::SettingsChooseThemeImage => "選択…",
        L10nKey::SettingsRemoveThemeImage => "削除",
        L10nKey::SettingsImageOpacity => "画像の不透明度",
        L10nKey::SettingsImageOpacityDesc => "背景色の上に画像をどれだけ強く表示するか",
        L10nKey::SettingsEditTheme => "テーマを編集",
        L10nKey::SettingsEditThemeIntro => "コピーを編集中。変更はすぐ反映・保存されます",
        L10nKey::SettingsBackgroundImage => "背景画像",
        L10nKey::SettingsBackgroundImageDesc => "背景色の上、テキストの下に表示されます",
        L10nKey::SettingsAnsiColors => "ANSI カラー",
        L10nKey::SettingsCustomThemes => "カスタムテーマ",
        L10nKey::SettingsThemesRejected => "テーマフォルダから読み込めなかったもの",
        L10nKey::ThemeDuplicateFailed => "テーマを複製できませんでした",
        L10nKey::ThemeSaveFailed => "テーマを保存できませんでした",
        L10nKey::OpenInFileManagerFailed => "{path} を開けませんでした",
        L10nKey::ExplorerMenuOpenIn => "tty7 で開く",
        L10nKey::ExplorerMenuOpenHere => "ここで tty7 を開く",
        L10nKey::SettingsDuplicateToEdit => "複製して編集",
        L10nKey::SettingsHosts => "ホスト",
        L10nKey::SettingsNothingMatches => "「{query}」に一致する項目がありません",
        L10nKey::SettingsInTty7 => "tty7 の設定",
        L10nKey::SettingsImportFromSshConfig => "~/.ssh/config からインポート",
        L10nKey::SettingsNoHostsYet => "まだホストがありません",
        L10nKey::SettingsAliasesLinked => "{count} 件のエイリアスがリンクされています",
        L10nKey::SettingsImportUnreadable => {
            "{path} を読み取れませんでした — 何もインポートされていません"
        }
        L10nKey::SettingsImportNoHosts => {
            "{path} にインポートできるホストがありません — ワイルドカードや Match のルールだけです"
        }
        L10nKey::SettingsImportSummary => {
            "ホスト {count} 件を追加 — {updated} 件を更新、{unchanged} 件は変更なし"
        }
        L10nKey::SettingsImportIgnored => {
            "tty7 に設定のないオプションが {count} 件あり、ファイルに残されています: {options}"
        }
        L10nKey::SettingsImportMoreOptions => "他 {count} 件",
        L10nKey::SettingsForgetPasswordSharedBody => {
            "他にも {count} 件のホストプロファイルが {endpoint} を使っているため、それらの接続でもパスワードの再入力が必要になります"
        }
        L10nKey::SettingsDeleteProfileCascade => {
            "{endpoint} を参照するリモートワークスペースのエントリが {count} 件あり、一緒に削除されます。リモートマシン上のセッションは動いたままで、新しいプロファイルで接続すれば一覧に戻ります。"
        }
        L10nKey::SettingsCouldntForgetPassword => {
            "{endpoint} のパスワードを消去できませんでした: {error}"
        }
        L10nKey::SettingsSecurity => "セキュリティ",
        L10nKey::SettingsSecurityIntro => "ホストは詳細設定でこれらを上書きできます",
        L10nKey::SettingsVerifyHostKeys => "ホストキーを検証",
        L10nKey::SettingsVerifyHostKeysDesc => {
            "サーバーのキーを known_hosts と照合します。オフではなりすましに気づけません"
        }
        L10nKey::WarnBeforeClosing => "閉じる前に警告",
        L10nKey::SettingsWarnBeforeClosingDesc => "SSH 接続中のタブを閉じる前に確認",
        L10nKey::SettingsNewHost => "新規ホスト",
        L10nKey::SettingsKeepEditing => "編集を続ける",
        L10nKey::SettingsHostRequired => "ホスト名が必要です — 保存されません",
        L10nKey::SettingsPortInvalid => "ポートは 1-65535 の範囲です — 空欄なら 22 です",
        L10nKey::SettingsAuthMode2Fa => "二要素認証 (2FA)",
        L10nKey::SettingsPassword => "パスワード",
        L10nKey::SettingsNameHint => "任意のラベル",
        L10nKey::SettingsHostHint => "ホスト名または IP",
        L10nKey::SettingsUserHint => "接続時に解決",
        L10nKey::SettingsPasswordHint => "接続時に入力する",
        L10nKey::SettingsKeyPassphrase => "鍵のパスフレーズ",
        L10nKey::SettingsPassphraseNeedsKey => {
            "先に鍵ファイルを指定してください。パスフレーズは解錠する鍵ごとに保存されます。"
        }
        L10nKey::SettingsCouldntSavePassword => "{endpoint} のパスワードを保存できません: {error}",
        L10nKey::SettingsCouldntSavePassphrase => "{key} のパスフレーズを保存できません: {error}",
        L10nKey::SettingsJumpHostUnknown => {
            "{jump_name} という名前のホストプロファイルはありません — 保存されません"
        }
        L10nKey::SettingsJumpHostSelf => {
            "ホストを自分自身のジャンプホストにはできません — 保存されません"
        }
        L10nKey::SettingsRulesOpenedWithConnection => "接続と同時に開くルール 1 件",
        L10nKey::SettingsFwdNeedsBoth => {
            "待受ポートとターゲットの host:port が必要です — 保存されません"
        }
        L10nKey::SettingsFwdNeedsListen => "待受ポートが必要です — 保存されません",
        L10nKey::SettingsProxyCommand => "ProxyCommand",
        L10nKey::SettingsProxyPortInvalid => {
            "ポートは 1-65535 の範囲です — ホストだけならデフォルトポートを使います"
        }
        L10nKey::SettingsX11ForwardingDesc => {
            if cfg!(target_os = "macos") {
                "X11 転送を要求（XQuartz が必要）"
            } else if cfg!(target_os = "windows") {
                "X11 転送を要求（VcXsrv や X410 などの X サーバーの起動が必要）"
            } else {
                "X11 転送を要求"
            }
        }
        L10nKey::SettingsDefault => "デフォルト",
        L10nKey::SettingsShell => "シェル",
        L10nKey::SettingsShellIntro => {
            "新しいターミナルで起動するプログラム。空欄なら{default}を使います。"
        }
        L10nKey::SettingsProgram => "シェルプログラム",
        L10nKey::SettingsProgramDesc => "PATH 上の名前か絶対パス。例: zsh、fish",
        L10nKey::SettingsArguments => "シェル引数",
        L10nKey::SettingsArgumentsDesc => "コマンドラインと同じ規則で分割。例: -l、-c \"echo hi\"",
        L10nKey::SettingsArgumentsInvalid => {
            "引用符が対応していないため、この値は保存されませんでした"
        }
        L10nKey::SettingsStartIn => "開始ディレクトリ",
        L10nKey::SettingsStartInDesc => "tty7 の起動ディレクトリ、ホームフォルダ、または固定パス",
        L10nKey::SettingsCustomPath => "カスタムパス",
        L10nKey::SettingsCustomPathDesc => "新しいシェルが起動するディレクトリ",
        L10nKey::SettingsWdInherit => "継承",
        L10nKey::SettingsWdHome => "ホーム",
        L10nKey::SettingsWdCustom => "カスタム",
        L10nKey::SettingsWdPathInvalid => {
            "このディレクトリは存在しないため、この値は保存されませんでした"
        }
        L10nKey::SettingsShellFooter => {
            "継承元のないシェル（ウィンドウの最初のタブなど）にのみ適用。新しいタブと分割はアクティブなペインのディレクトリを使います"
        }
        L10nKey::SettingsScrolling => "スクロール",
        L10nKey::SettingsScrollback => "スクロールバックバッファー",
        L10nKey::SettingsScrollbackDesc => {
            "各ペインに保存する履歴の行数。新しいペインに適用されます"
        }
        L10nKey::SettingsScrollSpeed => "スクロール速度",
        L10nKey::SettingsScrollSpeedDesc => "マウスホイールのスクロールに適用する倍率",
        L10nKey::SettingsSmoothScroll => "スムーズスクロール",
        L10nKey::SettingsSmoothScrollDesc => {
            "ホイールを滑らかにスクロール（トラックパッドは対象外）"
        }
        L10nKey::SettingsMouse => "マウス",
        L10nKey::SettingsFocusFollowsMouse => "フォーカスがマウスに追従する",
        L10nKey::SettingsFocusFollowsMouseDesc => {
            "クリックしなくてもペインにホバーするとフォーカスされる"
        }
        L10nKey::SettingsHideMouseWhileTyping => "入力時にマウスポインタを非表示",
        L10nKey::SettingsHideMouseWhileTypingDesc => {
            "入力中はポインタを隠し、次のマウス移動で再表示する"
        }
        L10nKey::SettingsMouseZoom => "ホイールで拡大縮小",
        L10nKey::SettingsMouseZoomDesc => "押しながらホイールを回すとフォントサイズが変わります",
        L10nKey::SettingsMouseZoomOff => "オフ",
        L10nKey::SettingsReportMouseToApps => "マウスイベントをアプリに報告",
        L10nKey::SettingsReportMouseToAppsDesc => "vim や tmux にクリックを渡す。Shift で端末側に",
        L10nKey::SettingsBell => "ベル通知",
        L10nKey::SettingsTerminalBell => "ターミナルベル",
        L10nKey::SettingsTerminalBellDesc => "ベル（^G）の通知方法",
        L10nKey::SettingsLinks => "リンク",
        L10nKey::DetectUrls => "URL を自動検出",
        L10nKey::SettingsDetectUrlsDesc => "ホバーで下線、{modifier}+クリックで開く",
        L10nKey::ForwardSshLoopbackLinks => "リモートポートを転送",
        L10nKey::SettingsForwardSshLoopbackLinksDesc => "リモートの localhost リンクをここで開く",
        L10nKey::SettingsOpenFilesInternal => "内蔵エディタ",
        L10nKey::SettingsOpenFilesSystem => "デフォルトアプリ",
        L10nKey::SettingsOpenFilesCommand => "コマンド",
        L10nKey::SettingsOpenFilesModeDesc => {
            "{modifier}+クリックで開くもの。行ジャンプとリモートファイルは内蔵エディタのみ"
        }
        L10nKey::LinkFileNotUnder => "{path} — {dir} にそのファイルはありません",
        L10nKey::LinkFileNoDirectory => {
            "{path} — このペインはどのディレクトリにいるかを報告していないため、相対パスの起点がありません"
        }
        L10nKey::LinkFileMissing => "{path} — そのパスには何もありません",
        L10nKey::LinkDirOutsideTree => {
            "{path} — 別のマシン上にあり、ファイルパネルで開いているどのフォルダにも含まれていません"
        }
        L10nKey::OpenFilesWith => "ファイルを開くアプリケーション",
        L10nKey::SettingsOpenFilesWithDesc => "{path}、{line}、{column} を使用。空欄ならデフォルト",
        L10nKey::SettingsBellModeOff => "オフ",
        L10nKey::SettingsBellModeVisual => "視覚的（画面点滅）",
        L10nKey::SettingsBellModeAudible => "音声（効果音）",
        L10nKey::SettingsBellModeBoth => "点滅 + 音声",
        L10nKey::SettingsPrompt => "プロンプトとコマンド履歴",
        L10nKey::SettingsPromptIntro => {
            "プロンプトでの tty7 独自のエディターとメニュー。オフでシェルに戻します"
        }
        L10nKey::SettingsPromptEditor => "tty7 のプロンプトエディター",
        L10nKey::SettingsPromptEditorDesc => {
            "入力行で選択・取り消し・メニューを使えます。オフでは ZLE、readline、fish に戻します"
        }
        L10nKey::SettingsNeedsPromptEditor => {
            "プロンプトエディターが必要です。オフの間、このキーはすでにシェルのものです"
        }
        L10nKey::SettingsTabCompletion => "タブ補完",
        L10nKey::SettingsTabCompletionDesc => {
            "Tab で tty7 の補完メニューを開きます。オフならシェルへ"
        }
        L10nKey::SettingsHistorySearch => "コマンド履歴検索",
        L10nKey::SettingsHistorySearchDesc => {
            "⌃R で tty7 のファジー履歴検索を開きます。オフならシェルへ"
        }
        L10nKey::SettingsSelectionClipboard => "選択とクリップボード",
        L10nKey::SettingsSmartSelection => "スマート選択",
        L10nKey::SettingsSmartSelectionDesc => "ダブルクリックで URL やパス全体を選択",
        L10nKey::SettingsCopyOnSelect => "選択時に自動コピー",
        L10nKey::SettingsCopyOnSelectDesc => {
            if cfg!(target_os = "macos") {
                "マウスでテキストを選択するとすぐにクリップボードへコピーされます。⌘C は不要です"
            } else {
                "マウスでテキストを選択するとすぐにクリップボードへコピーされます。Ctrl+Shift+C は不要です"
            }
        }
        L10nKey::SettingsTrimTrailingSpaces => "コピー時に末尾の空白を除去",
        L10nKey::SettingsTrimTrailingSpacesDesc => "コピーした各行の末尾の空白を除去する",
        L10nKey::SettingsKeyboard => "キーボード",
        L10nKey::SettingsOptionAsMeta => "Option（⌥）を Meta として使用",
        L10nKey::SettingsOptionAsMetaDesc => "⌥+キーを Meta として送る（⌥B で 1 語戻る）",
        L10nKey::SettingsOfflineMachines => {
            "未接続の保存済みマシンがさらに {count} 台あります。いずれかでワークスペースを開くと、そこにフックをインストールできます"
        }
        L10nKey::SettingsSyncWithSystem => "外観",
        L10nKey::SettingsSyncWithSystemDesc => {
            "OS の外観に従い、ライトとダークのテーマを別々に使用する"
        }
        L10nKey::SettingsLegiblePalette => "明色の可読性",
        L10nKey::SettingsLegiblePaletteDesc => "背景上で読みにくい明色を自動調整します",
        L10nKey::SettingsCustom => "カスタム",
        L10nKey::SettingsCustomValue => "カスタム ({value})",
        L10nKey::SettingsDark => "ダーク",
        L10nKey::SettingsLight => "ライト",
        L10nKey::SettingsStartupWindow => "起動時のウィンドウ状態",
        L10nKey::SettingsStartupWindowDesc => "tty7 起動時のウィンドウ状態",
        L10nKey::SettingsRememberWindowSize => "ウィンドウサイズと位置を記憶",
        L10nKey::SettingsRememberWindowSizeDesc => "前回終了時のサイズと位置でウィンドウを開きます",
        L10nKey::SettingsRestoreLastLayout => "前回のレイアウトを復元",
        L10nKey::SettingsRestoreLastLayoutDesc => {
            "起動時に前回のタブ、分割、ディレクトリを復元します"
        }
        L10nKey::SettingsShowTrayIcon => "システムトレイアイコンを表示",
        L10nKey::SettingsShowTrayIconDesc => "システムトレイに tty7 のアイコンを表示",
        L10nKey::SettingsTabs => "タブ",
        L10nKey::SettingsNewTabPosition => "新規タブの表示位置",
        L10nKey::SettingsConfirmClose => "閉じる前に確認",
        L10nKey::SettingsConfirmCloseDesc => {
            "タブやペインを閉じる前に確認するタイミング。「閉じる前に警告」を有効にした SSH ホストは常に確認します"
        }
        L10nKey::ConfirmCloseNever => "確認しない",
        L10nKey::ConfirmCloseWhenBusy => "実行中のときのみ",
        L10nKey::ConfirmCloseAlways => "常に確認",
        L10nKey::SettingsNewTabPositionDesc => "新しく開いたタブが挿入される場所",
        L10nKey::SettingsTabBarPosition => "タブバーの位置",
        L10nKey::SettingsTabBarPositionDesc => {
            "タブを上部の横一列または左側の縦サイドバーとして表示"
        }
        L10nKey::SettingsSidebarGrouping => "自動グループ化",
        L10nKey::SettingsSidebarGroupingDesc => {
            "固定していないタブを git リポジトリごと、SSH タブをホストごとにまとめます"
        }
        L10nKey::DocumentDock => "ターミナルの隣にドック",
        L10nKey::DocumentFill => "ウィンドウ全体",
        L10nKey::SettingsNotifications => "通知",
        L10nKey::SettingsNotifyOnCommandFinish => "コマンド終了時に通知",
        L10nKey::SettingsNotifyOnCommandFinishDesc => "長いコマンドの完了をデスクトップに通知",
        L10nKey::SettingsNotifyThreshold => "コマンド実行時間の下限",
        L10nKey::SettingsNotifyThresholdDesc => {
            "この時間以上実行されたコマンドの完了を通知します。"
        }
        L10nKey::NotifyModeNever => "通知しない",
        L10nKey::NotifyModeUnfocused => "非フォーカス時のみ",
        L10nKey::NotifyModeAlways => "常に通知",
        L10nKey::ProgramNotesDropped => "このペインのほかの通知は表示されませんでした",
        L10nKey::SettingsStartupNormal => "通常サイズ",
        L10nKey::SettingsStartupMaximized => "最大化",
        L10nKey::SettingsStartupFullscreen => "全画面",
        L10nKey::SettingsAfterCurrent => "現在のタブの隣",
        L10nKey::SettingsAtEnd => "末尾",
        L10nKey::SettingsTop => "上部",
        L10nKey::SettingsLeft => "左側",
        L10nKey::SettingsPrefix => "プレフィックスキー",
        L10nKey::SettingsKeybindingsIntroDesc => {
            "ショートカットをクリックして新しいキーを押します。続けて押すと Ctrl-B X のようなシーケンスに。Esc で取消、Backspace で削除"
        }
        L10nKey::KeybindGoToTab => "タブ {n} へ移動",
        L10nKey::KeybindGoToWorkspace => "ワークスペース {n} へ移動",
        L10nKey::KeybindInsertNewline => "改行を挿入",
        L10nKey::SettingsAboutDesc1 => {
            "長く続く作業のためのターミナルワークベンチ。セッションはウィンドウを閉じても続き、リモートもローカルと同じように扱えます。"
        }
        L10nKey::SettingsDefaultTerminal => "デフォルトのターミナル",
        L10nKey::SettingsDefaultTerminalDesc => {
            "Unix 実行ファイル、SSH リンク、man ページを tty7 で開きます"
        }
        L10nKey::SettingsDefaultTerminalSet => "デフォルトのターミナルに設定",
        L10nKey::SettingsDefaultTerminalSetSuccess => {
            "tty7 を対応するターミナルファイルとリンクのデフォルトハンドラに設定しました。"
        }
        L10nKey::SettingsDefaultTerminalSetFailed => {
            "tty7 をデフォルトのターミナルに設定できませんでした: {error}"
        }
        L10nKey::SettingsVersion => "バージョン",
        L10nKey::SettingsUpdates => "アップデート",
        L10nKey::SettingsUpdateAndRelaunch => "更新して再起動",
        L10nKey::SettingsUpdateViewRelease => "リリースページを開く",
        L10nKey::SettingsUpdateChecking => "アップデートを確認中…",
        L10nKey::SettingsUpdateUpToDate => "最新バージョンを使用しています",
        L10nKey::SettingsUpdateDownloadingPercent => {
            "アップデートをダウンロード中… {size} 中 {percent}%"
        }
        L10nKey::SettingsUpdateDownloadingBytes => "アップデートをダウンロード中… {received}",
        L10nKey::SettingsUpdateVerifying => "ダウンロードしたアップデートを検証中…",
        L10nKey::SettingsUpdateInstalling => "アップデートを適用して再起動中…",
        L10nKey::SettingsUpdateCheckNow => "今すぐ確認",
        L10nKey::SettingsUpdateCancel => "ダウンロードを中止",
        L10nKey::SettingsUpdateRetry => "再試行",
        L10nKey::SettingsUpdateDismiss => "閉じる",
        L10nKey::SettingsUpdateDownloadManually => "手動でダウンロード",
        L10nKey::SettingsUpdateFailedTitle => "{version} へのアップデートに失敗しました。",
        L10nKey::SettingsUpdateReady => {
            "{version} のダウンロードと検証が完了し、インストールできます。"
        }
        L10nKey::SettingsUpdateReadyNextLaunch => "次回 tty7 を起動したときに適用されます。",
        L10nKey::SettingsUpdateInstallNow => "インストールして再起動",
        L10nKey::SettingsUpdateDiscard => "破棄",
        L10nKey::SettingsAutoDownload => "アップデートをバックグラウンドでダウンロード",
        L10nKey::SettingsAutoDownloadDesc => {
            "更新をバックグラウンドで取得し、再起動だけで適用。確認なしにはインストールしません"
        }
        L10nKey::SettingsUpdateChannel => "更新チャンネル",
        L10nKey::SettingsUpdateChannelDesc => "Nightly は毎晩最新コードからビルド（未テスト）",
        L10nKey::SettingsUpdateChannelStable => "安定版",
        L10nKey::SettingsUpdateChannelNightly => "ナイトリー",
        L10nKey::UpdateDialogTitle => "アップデートがあります",
        L10nKey::UpdateDialogDetail => {
            "tty7 {version} が利用できます（現在 {current}）。インストールするとアプリが再起動します。tty7 server は動いたままなので、ペインの中身は残ります"
        }
        L10nKey::UpdateDialogDetailWindows => {
            "tty7 {version} が利用できます（現在 {current}）。インストールするとアプリと tty7 server が再起動します。ペインのプロセスは終了し、タブとレイアウトは新しいシェルで復元されます"
        }
        L10nKey::UpdateDialogDetailManual => {
            "tty7 {version} が利用できます（現在 {current}）。{hint}"
        }
        L10nKey::UpdateDialogCannotSelfUpdate => "このインストールは自動更新できません。",
        L10nKey::UpdateDialogLater => "後で",
        L10nKey::UpdateDialogNextLaunch => "次回起動時にインストール",
        L10nKey::UpdateDialogNeedsElevation => {
            "tty7 は全ユーザー向けにインストールされているため、インストール前に Windows の管理者承認が一度求められます。tty7 自体が管理者権限で実行されることはありません"
        }
        L10nKey::SettingsUpdateCheckFailed => "アップデートを確認できませんでした: {error}",
        L10nKey::SettingsUpdatePrepareFailed => "アップデートに失敗しました: {error}",
        L10nKey::SettingsUpdateLaunchFailed => "インストーラーを起動できませんでした: {error}",
        L10nKey::SettingsUpdateUnsupportedMacos => {
            "この tty7 は書き込み可能な tty7.app バンドルにないため、自分自身を置き換えられません。「アプリケーション」へ移動するか、リリースページから更新してください"
        }
        L10nKey::SettingsUpdateUnsupportedLinux => {
            "このアーキテクチャ向けの Linux パッケージはリリースにありません。ソースからビルドするか、パッケージマネージャーをご利用ください"
        }
        L10nKey::SettingsUpdateLinuxPackage => {
            "Linux は手動で更新します。リリースページから {name} をダウンロードするか、パッケージマネージャーをご利用ください"
        }
        L10nKey::SettingsUpdateUnsupportedWindows => {
            "この tty7 は認識可能な Inno Setup 版でもポータブル ZIP 版でもないため、自動更新できません。リリースページを開いて手動で更新してください"
        }
        L10nKey::SettingsUpdateWindowsAllUsers => {
            "tty7 はすべてのユーザー向けにインストールされており、置き換えには管理者権限が必要ですが、tty7 は自ら昇格を要求しません。リリースページからインストーラーを実行して更新してください"
        }
        L10nKey::SettingsUpdateUnsupportedPlatform => {
            "このプラットフォームでは自動インストールを利用できません。リリースページを開いてください"
        }
        L10nKey::SettingsUpdateMissingPackage => {
            "このリリースには、現在のインストール形式に合う {name} パッケージがありません。リリースページを開いて別のパッケージを選んでください"
        }
        L10nKey::SettingsUpdateMissingChecksums => {
            "このリリースには checksums.txt がないため、tty7 は自動インストールを行いません"
        }
        L10nKey::SettingsVersionAvailable => "バージョン {version} が利用可能です",
        L10nKey::SettingsCheckUpdatesDesc => "自動更新できない場合はリリースページを開く",
        L10nKey::SettingsCheckUpdatesOnLaunch => "起動時にアップデートを確認",
        L10nKey::SettingsServer => "tty7 server",
        L10nKey::SettingsServerDesc => "ターミナルセッションをバックグラウンドで実行し続けます",
        L10nKey::SettingsAppHttpProxy => "アップデート用プロキシ",
        L10nKey::SettingsAppHttpProxyDesc => "tty7 の更新チェック用。空欄ならシステム設定",
        L10nKey::SettingsAppHttpProxyInvalid => {
            "プロキシアドレスとして正しくないため、この値は保存されませんでした"
        }
        L10nKey::SettingsSearchAboutKeywords => {
            "バージョン ライセンス クレジット ビルド 更新 確認 github about version license credits update check"
        }
        L10nKey::SettingsSearchAppHttpProxyKeywords => {
            "プロキシ 通信 ネットワーク ダウンロード アップデート proxy http https socks socks5 clash v2ray network download update"
        }
        L10nKey::SettingsSearchAnsiColorsKeywords => {
            "パレット 16 ANSI カラー ターミナル テーマ ansi colors palette terminal theme colours"
        }
        L10nKey::SettingsSearchBackgroundImageKeywords => {
            "背景画像 壁紙 画像 写真 テーマ background image wallpaper picture theme"
        }
        L10nKey::SettingsSearchImageOpacityKeywords => {
            "背景画像 不透明度 透明度 強さ 壁紙 background image opacity strength fade"
        }
        L10nKey::SettingsSearchArgumentsKeywords => {
            "シェル フラグ ログイン 引数 arguments shell flags login args"
        }
        L10nKey::SettingsSearchBlurKeywords => {
            "透明度 半透明 すりガラス ウィンドウ 背景 blur transparency translucent frosted vibrancy window background"
        }
        L10nKey::SettingsSearchBoldFontKeywords => {
            "タイプフェイス 太字 ウェイト bold font typeface weight"
        }
        L10nKey::SettingsSearchCopyOnSelectKeywords => {
            "クリップボード 選択 コピー マウス copy on select clipboard selection yank mouse"
        }
        L10nKey::SettingsSearchCursorBlinkKeywords => {
            "カーソル 点滅 フラッシュ cursor blink caret blinking flash"
        }
        L10nKey::SettingsSearchCursorShapeKeywords => {
            "カーソル 形状 ブロック バー アンダーライン ビーム cursor shape caret block bar underline beam"
        }
        L10nKey::SettingsSearchPromptCursorShapeKeywords => {
            "プロンプト カーソル 形状 ブロック バー 下線 prompt cursor shape caret block bar underline beam"
        }
        L10nKey::SettingsSearchCustomThemesKeywords => {
            "テーマ 複製 編集 色 フォルダ 背景画像 壁紙 yaml インポート custom themes duplicate edit colors folder import background image wallpaper"
        }
        L10nKey::SettingsSearchDetectUrlsKeywords => {
            "リンク ハイパーリンク クリック可能 開く detect urls links hyperlink clickable open"
        }
        L10nKey::SettingsSearchDimInactivePanesKeywords => {
            "非アクティブ ペイン 暗く フォーカス 分割 fade unfocused inactive split pane focus opacity highlight active dimming"
        }
        L10nKey::SettingsSearchAutoHideTitlebarButtonsKeywords => {
            "自動 隠す タイトルバー ボタン ホバー ポインタ すっきり 新規タブ サイドバー auto hide title bar buttons hover"
        }
        L10nKey::SettingsSearchFocusFollowsMouseKeywords => {
            "ペイン ホバー アクティブ focus follows mouse pane hover activate"
        }
        L10nKey::SettingsSearchFontFamilyKeywords => {
            "タイプフェイス 等幅 タイポグラフィ font family monospace typography typeface"
        }
        L10nKey::SettingsSearchFontLigaturesKeywords => {
            "タイポグラフィ グリフ fira font ligatures typography glyph fira"
        }
        L10nKey::SettingsSearchFontThickenKeywords => {
            "フォントスムージング 太字 細字 ウェイト font smoothing thicken bold weight thin AppleFontSmoothing"
        }
        L10nKey::SettingsSearchFontSizeKeywords => {
            "タイポグラフィ 文字 拡大 縮小 ズーム font size typography text bigger smaller zoom"
        }
        L10nKey::SettingsSearchForwardSshLoopbackLinksKeywords => {
            "ssh リモート ポート トンネル localhost フォワード リンク 自動転送 forward ssh loopback links tunnel ports"
        }
        L10nKey::SettingsSearchHideMouseWhileTypingKeywords => {
            "カーソル ポインタ 自動非表示 hide mouse while typing cursor pointer autohide"
        }
        L10nKey::SettingsSearchHistorySearchKeywords => {
            "ctrl-r 逆検索 ファジー検索 履歴 fzf プロンプト history search ctrl-r reverse fuzzy recall prompt"
        }
        L10nKey::SettingsSearchHostsKeywords => {
            "ssh ホスト 接続 保存 プロファイル インポート ssh_config 管理 追加 編集 クイック接続 hosts ssh profile import connect manage"
        }
        L10nKey::SettingsSearchItalicFontKeywords => "タイプフェイス 斜体 italic oblique typeface",
        L10nKey::SettingsSearchKeybindingsKeywords => {
            "ショートカット ホットキー キーボード バインディング コード tmux プリセット 再バインド プレフィックス keybindings shortcut hotkey binding chord prefix"
        }
        L10nKey::SettingsSearchKeybindingsTitle => "キーボードショートカット",
        L10nKey::SettingsSearchLineHeightKeywords => {
            "タイポグラフィ リーディング 行間 line height typography leading spacing"
        }
        L10nKey::SettingsSearchUiFontFamilyKeywords => {
            "インターフェース フォント ファミリー UI 書体 タブ サイドバー interface font family ui typeface"
        }
        L10nKey::SettingsSearchNewTabPositionKeywords => {
            "タブ 順序 末尾 現在のタブの隣 new tab position tabs order end after current"
        }
        L10nKey::SettingsSearchConfirmCloseKeywords => {
            "閉じる 確認 タブ ペイン 実行中 アイドル 常に しない confirm close tab pane ask prompt busy idle always never"
        }
        L10nKey::SettingsSearchNotifyOnCommandFinishKeywords => {
            "通知 アラート 完了 osc デスクトップ バナー 長い コマンド notify on command finish notification alert desktop"
        }
        L10nKey::SettingsSearchNotifyThresholdKeywords => {
            "通知 アラート 秒 時間 長い コマンド 遅延 notify threshold notification alert seconds duration delay"
        }
        L10nKey::SettingsSearchOpacityKeywords => {
            "透明度 半透明 透ける ウィンドウ alpha opacity transparency translucent window"
        }
        L10nKey::SettingsSearchOpenFilesWithKeywords => {
            "リンク ファイル エディタ コマンド 外部アプリ パス 行 列 open files with editor external app path line column"
        }
        L10nKey::SettingsSearchOptionAsMetaKeywords => {
            "alt キーボード 修飾キー エスケープ macos option meta option acts as meta keyboard modifier"
        }
        L10nKey::SettingsSearchProgramKeywords => {
            "シェル バイナリ zsh bash fish nu nushell pwsh powershell 実行可能 起動 program shell binary executable launch"
        }
        L10nKey::SettingsSearchRememberWindowSizeKeywords => {
            "ウィンドウ サイズ 位置 境界 ジオメトリ 起動 記憶 remember window size position bounds geometry launch startup"
        }
        L10nKey::SettingsSearchReportMouseToAppsKeywords => {
            "マウス レポート vim tmux クリック スクロール shift パススルー report mouse to apps vim tmux passthrough"
        }
        L10nKey::SettingsSearchRestoreLastLayoutKeywords => {
            "復元 セッション 前回 タブ 分割 開き直し 起動 レイアウト restore last layout session previous tabs splits reopen launch"
        }
        L10nKey::SettingsSearchScrollSpeedKeywords => {
            "マウス ホイール 倍率 スクロール scroll speed mouse wheel multiplier scrolling"
        }
        L10nKey::SettingsSearchSmoothScrollKeywords => {
            "スムーズ スクロール アニメーション ホイール トラックパッド smooth animation ease wheel trackpad"
        }
        L10nKey::SettingsSearchUpdateChannelKeywords => {
            "更新 チャンネル 安定版 ナイトリー リリース update channel stable nightly release"
        }
        L10nKey::SettingsSearchCheckUpdatesOnLaunchKeywords => {
            "起動時 更新 確認 自動 update check launch startup automatic"
        }
        L10nKey::SettingsSearchAutoDownloadKeywords => {
            "バックグラウンド ダウンロード 更新 インストール 通信量 update download background install metered"
        }
        L10nKey::SettingsSearchScrollbackKeywords => {
            "履歴 バッファ 行数 スクロール scrollback history buffer lines scroll"
        }
        L10nKey::SettingsSearchShowTrayIconKeywords => {
            "トレイ メニューバー ステータス アイコン 通知 システム tray icon menu bar status system"
        }
        L10nKey::SettingsSearchSidebarGroupingKeywords => {
            "タブ グループ 自動 リポジトリ git ssh ホスト 固定 未分類 サイドバー sidebar auto grouping tabs repo repository pinned pin host ungrouped"
        }
        L10nKey::SettingsSearchSmartSelectionKeywords => {
            "ダブルクリック 単語 url パス 選択 セマンティック 括弧 メール smart selection double click word url path bracket email"
        }
        L10nKey::SettingsSearchStartInKeywords => {
            "cwd 作業ディレクトリ 起動 フォルダ パス ホーム 継承 カスタム start in working directory home inherit custom"
        }
        L10nKey::SettingsSearchSyncWithSystemKeywords => {
            "テーマ ダーク ライト 自動 os 外観 モード sync with system theme dark light auto follow appearance"
        }
        L10nKey::SettingsSearchLegiblePaletteKeywords => {
            "可読 コントラスト 明色 パレット パラメーター 修正 legible bright contrast palette parameter"
        }
        L10nKey::SettingsSearchPromptEditorKeywords => {
            "プロンプト エディター ネイティブ シェル 入力 行編集 キーバインド 貼り付け prompt editor native shell input zle readline"
        }
        L10nKey::SettingsSearchTabBarPositionKeywords => {
            "タブ 垂直 サイドバー 左 上 レイアウト レール tab bar position tabs vertical sidebar left top rail"
        }
        L10nKey::SettingsSearchTabCompletionKeywords => {
            "補完 メニュー サジェスト タブ プロンプト tab completion menu suggestions prompt"
        }
        L10nKey::SettingsSearchTerminalBellKeywords => {
            "ベル 可聴 視覚 フラッシュ サウンド サイレント ビープ 両方 ^g terminal bell audible visual flash sound silence beep both"
        }
        L10nKey::SettingsSearchThemeKeywords => {
            "外観 色 配色 ダーク ライト パレット 背景 前景 アクセント 同期 システム os 自動 theme appearance color scheme palette background foreground accent sync auto"
        }
        L10nKey::SettingsSearchTrimTrailingSpacesKeywords => {
            "クリップボード 空白 コピー trim trailing spaces copy whitespace clipboard"
        }
        L10nKey::SettingsSearchVerifyHostKeysKeywords => {
            "ssh セキュリティ known_hosts フィンガープリント mitm ホストキー 検証 verify host keys fingerprint known_hosts"
        }
        L10nKey::SettingsSearchWarnBeforeClosingKeywords => {
            "ssh 確認 閉じる タブ ペイン ライブ セッション セキュリティ warn before closing ssh confirm tab pane live session"
        }
        L10nKey::SettingsSearchStartupWindowKeywords => {
            "起動 開く 最大化 全画面 通常 startup window launch maximized fullscreen normal"
        }
        L10nKey::SwitcherNoMatch => "一致するワークスペースまたはマシンがありません",
        L10nKey::Ok => "OK",
        L10nKey::SftpNoTransfers => "転送はまだありません",
        L10nKey::SftpPanelTitleFiles => "ファイル",
        L10nKey::SftpTooltipRefresh => "更新",
        L10nKey::SftpTooltipMore => "その他",
        L10nKey::SftpMenuNewFolder => "新しいフォルダ",
        L10nKey::SftpMenuNewFile => "新しいファイル",
        L10nKey::SftpMenuUpload => "アップロード…",
        L10nKey::SftpMenuGotoShellCwd => "シェルの作業ディレクトリへ移動",
        L10nKey::SftpMenuHideTransferHistory => "転送履歴を非表示",
        L10nKey::SftpMenuTransferHistory => "転送履歴",
        L10nKey::SftpEditNewFolder => "新しいフォルダ",
        L10nKey::SftpEditNewFile => "新しいファイル",
        L10nKey::SftpEditRename => "名前を変更",
        L10nKey::SftpEditPermissions => "権限 · {mode}",
        L10nKey::SftpLoading => "読み込み中…",
        L10nKey::SftpEmptyDirectory => "空のディレクトリです",
        L10nKey::SftpListRetry => "再試行",
        L10nKey::SftpListGoUp => "上の階層へ",
        L10nKey::SftpContextOpen => "開く",
        L10nKey::SftpContextEdit => "編集",
        L10nKey::SftpContextFollowSymlink => "シンボリックリンクを辿る",
        L10nKey::SftpContextRename => "名前を変更",
        L10nKey::SftpContextChmod => "chmod…",
        L10nKey::SftpTransferSummaryRunning => "{count} 件転送中 · {pct}%",
        L10nKey::SftpTransferSummaryFailed => "{count} 件失敗",
        L10nKey::SftpTransferSummaryIdle => "転送",
        L10nKey::SftpTransferProgress => "{done} / {total} ({pct}%)",
        L10nKey::SftpTransferDone => "完了",
        L10nKey::SftpTransferCancelled => "キャンセル済み",
        L10nKey::SftpTransferError => "エラー",
        L10nKey::SftpTransferListFailed => "転送状況を取得できませんでした: {error}",
        L10nKey::SftpPasteUploadFailed => {
            "{name} を {host} にアップロードできませんでした: {error}"
        }
        L10nKey::LinkFileOpenFailed => "{path} を開けませんでした: {error}",
        L10nKey::ForwardDisconnected => "切断済み",
        L10nKey::ForwardDisconnectedFrom => "{host} から切断されました",
        L10nKey::SshEditProfile => "接続を編集…",
        L10nKey::ForwardTooltipAdd => "フォワードを追加",
        L10nKey::ForwardTooltipRemove => "削除",
        L10nKey::ForwardTooltipTurnOn => "オンにする",
        L10nKey::ForwardTooltipTurnOff => "オフにする — ルールは残ります",
        L10nKey::ForwardCopyError => "エラーをコピー",
        L10nKey::ForwardSwitchFailed => "フォワードを切り替えられませんでした — {error}",
        L10nKey::ForwardLocal => "ローカル",
        L10nKey::ForwardRemote => "リモート",
        L10nKey::ForwardDynamic => "ダイナミック",
        L10nKey::ForwardBindLabel => "バインド",
        L10nKey::ForwardToLabel => "転送先",
        L10nKey::ForwardSocksLabel => "SOCKS",
        L10nKey::ForwardAdd => "追加",
        L10nKey::ForwardPortLabel => "リモートポート",
        L10nKey::ForwardPortHere => "localhost:{port} で開きます",
        L10nKey::ForwardNeedsPort => "ポートは 1 から 65535 までの数字です。",
        L10nKey::ForwardAdvancedToggle => "詳細",
        L10nKey::ForwardSimpleToggle => "シンプル",
        L10nKey::ForwardRequestFailed => "セッションに届きませんでした。何も変更していません",
        L10nKey::FileTreePlaceholderFileName => "ファイル名",
        L10nKey::FileTreePlaceholderFolderName => "フォルダ名",
        L10nKey::FileTreePlaceholderNewName => "新しい名前",
        L10nKey::FileTreeDeleteTitle => "「{name}」を削除しますか？",
        L10nKey::FileTreeDeleteFolderBody => {
            "フォルダとその中のすべての項目が削除されます。この操作は元に戻せません。"
        }
        L10nKey::FileTreeDeleteFileBody => "この操作は元に戻せません。",
        L10nKey::SftpDeleteFolderBody => {
            "{host} 上でフォルダとその中身がすべて削除されます。リモート側にゴミ箱はありません。"
        }
        L10nKey::SftpDeleteFileBody => {
            "{host} 上でファイルが削除されます。リモート側にゴミ箱はありません。"
        }
        L10nKey::FileTreeDeleteFailed => "{name} を削除できませんでした",
        L10nKey::FileTreeCreateFailed => "{name} を作成できませんでした",
        L10nKey::FileTreeRenameFailed => "{name} の名前を変更できませんでした",
        L10nKey::FileTreeDownloadFailed => "{name} をダウンロードできませんでした",
        L10nKey::FileTreeDownloaded => "{path} にダウンロードしました",
        L10nKey::FileTreeDownloadTooLarge => {
            "{limit} MB を超えています。scp または rsync でダウンロードしてください"
        }
        L10nKey::FileTreeContextOpen => "開く",
        L10nKey::FileTreeContextCdHere => "ここで cd",
        L10nKey::FileTreeContextPinAsGroup => "グループとして固定",
        L10nKey::FileTreeContextInsertPath => "ターミナルにパスを挿入",
        L10nKey::FileTreeContextNewFile => "新しいファイル",
        L10nKey::FileTreeContextNewFolder => "新しいフォルダ",
        L10nKey::FileTreeContextRename => "名前を変更",
        L10nKey::FileTreeContextCopyPath => "パスをコピー",
        L10nKey::FileTreeContextCopyHostPath => "host:path 形式でコピー",
        L10nKey::FileTreeContextHideDotfiles => "ドットファイルを非表示",
        L10nKey::FileTreeContextShowDotfiles => "ドットファイルを表示",
        L10nKey::FileTreeTooltipRefresh => "更新",
        L10nKey::FileTreeNotAutoRefreshing => "自動更新されていません",
        L10nKey::FileTreeWatchRetry => "再試行",
        L10nKey::FileDropIntoItself => "フォルダを自分自身の中にはコピーできません",
        L10nKey::FileDropNotHere => "このマシンにはありません",
        L10nKey::FileDropNameTaken => "同じドロップ内の別の項目がすでにこの名前を使っています",
        L10nKey::FileDropTooDeep => "フォルダの入れ子が {n} 階層を超えています",
        L10nKey::FileDropTooLarge => "{limit} MB を超えています。SFTP で転送してください",
        L10nKey::FileDropNoWorkingName => "隣に空いている一時的な名前がなく、先にコピーできません",
        L10nKey::FileDropLeftAside => {
            "新しいコピーを所定の位置に移せませんでした。元のものは同じフォルダの「{name}」になっています"
        }
        L10nKey::FileDropReplaceTitle => "「{name}」を置き換えますか？",
        L10nKey::FileDropReplaceManyTitle => "{n} 項目を置き換えますか？",
        L10nKey::FileDropReplaceBody => {
            "このフォルダには同じ名前のものがすでにあります。置き換えると元に戻せません"
        }
        L10nKey::FileDropReplace => "置き換える",
        L10nKey::FileDropFailed => "{name} をコピーできませんでした",
        L10nKey::FileDropFailedMany => "{name} をコピーできませんでした。他に {n} 件も失敗しました",
        L10nKey::SshPromptNewKey => "新しいキー {fingerprint}",
        L10nKey::SshPromptOldKey => "以前のキー {old_fingerprint}",
        L10nKey::SshPromptHostKeyNewAlgorithm => {
            "このホストはすでに {previous_algorithm} キーで登録されています。これはそれを置き換えるものではなく、新しい {algorithm} キーです"
        }
        L10nKey::SshPromptTypeYesToOverride => "「yes」を入力すると「上書き」が有効になります",
        L10nKey::EditorCantOpen => "{path} を開けません: {e}",
        L10nKey::EditorCantRead => "{path} を読み取れません: {e}",
        L10nKey::EditorSaveFailed => "{name} を保存できませんでした",
        L10nKey::EditorUnsavedChanges => "「{name}」には保存されていない変更があります",
        L10nKey::EditorDiscard => "破棄",
        L10nKey::EditorNoFileOpen => "開かれているファイルはありません",
        L10nKey::EditorStripSearch => "開いている {n} 個のファイルを検索",
        L10nKey::EditorStripAllFiles => "開いているすべてのファイル",
        L10nKey::EditorStripHidden => "非表示 · {n}",
        L10nKey::EditorStripInBar => "タブバーに表示中",
        L10nKey::EditorStripNoMatch => "一致する開いているファイルはありません",
        L10nKey::EditorStripCloseSaved => "保存済みを閉じる",
        L10nKey::EditorStripCloseOthers => "ほかを閉じる",
        L10nKey::EditorBackToTerminal => "ターミナルに戻る (Esc)",
        L10nKey::EditorLnCol => "行 {line}, 列 {column}",
        L10nKey::EditorSelections => "（{n} 個の選択範囲）",
        L10nKey::EditorEdit => "編集",
        L10nKey::EditorPreview => "プレビュー",
        L10nKey::EditorWrapOn => "折り返し: オン",
        L10nKey::EditorWrapOff => "折り返し: オフ",
        L10nKey::EditorFileTooLarge => "「{path}」はエディタで開くには大きすぎます（{size} MB）",
        L10nKey::EditorBinaryFile => "「{path}」はバイナリファイルのようです",
        L10nKey::EditorUntitled => "無題-{n}",
        L10nKey::EditorUnsavedChangesMany => "{count} 個のファイルに未保存の変更があります",
        L10nKey::EditorSaveAll => "すべて保存",
        L10nKey::EditorSaveConflictTitle => "「{name}」はディスク上で変更されました",
        L10nKey::EditorSaveConflictBody => {
            "ここで開いた後に別のプログラムが変更しました。上書きすると、その変更はあなたの内容で置き換えられます。"
        }
        L10nKey::EditorOverwrite => "上書き",
        L10nKey::EditorEncodeFailedTitle => "「{name}」を {encoding} で保存できません",
        L10nKey::EditorEncodeFailedBody => {
            "{encoding} で表せない文字「{ch}」が含まれています。代わりに UTF-8 で保存しますか？"
        }
        L10nKey::EditorSaveAsUtf8 => "UTF-8 で保存",
        L10nKey::EditorAlreadyOpen => "「{path}」はすでにエディタで開かれています",
        L10nKey::EditorGoToLine => "行へ移動",
        L10nKey::EditorGoToLineAction => "行へ移動…",
        L10nKey::EditorGoToMatchingBracket => "対応する括弧へ移動",
        L10nKey::EditorToggleComment => "コメントの切り替え",
        L10nKey::EditorMoveLineUp => "行を上へ移動",
        L10nKey::EditorMoveLineDown => "行を下へ移動",
        L10nKey::EditorDuplicateLine => "行を複製",
        L10nKey::EditorDeleteLine => "行を削除",
        L10nKey::EditorCopyRelativePath => "相対パスをコピー",
        L10nKey::EditorProblemsTitle => "問題",
        L10nKey::EditorProblemsToggle => "問題の表示切り替え",
        L10nKey::EditorProblemsNone => "開いているファイルに問題はありません。",
        L10nKey::EditorProblemsMore => "…ほか {n} 件",
        L10nKey::SettingsEditor => "エディタ",
        L10nKey::SettingsEditorLsp => "言語サーバー",
        L10nKey::SettingsEditorLspDesc => {
            "対応するファイルで言語サーバーを起動し、エラー表示・補完・定義へ移動を使えるようにします。このマシン上のファイルのみ。"
        }
        L10nKey::SettingsEditorSoftWrap => "長い行を折り返す",
        L10nKey::SettingsEditorSoftWrapDesc => {
            "ファイルを折り返し表示で開きます。ステータスバーの折り返しボタンでファイルごとに切り替えられます。"
        }
        L10nKey::SettingsEditorMarkdownPreview => "Markdown をレンダリングして開く",
        L10nKey::SettingsEditorMarkdownPreviewDesc => {
            "Markdown ファイルを開いたとき、ソースではなくレンダリングしたプレビューを表示します。"
        }
        L10nKey::SettingsSearchEditorLspKeywords => "lsp 言語サーバー 診断 エラー 警告 補完 定義",
        L10nKey::SettingsSearchEditorSoftWrapKeywords => "折り返し 長い行 wrap",
        L10nKey::SettingsSearchEditorMarkdownPreviewKeywords => {
            "markdown プレビュー レンダリング md"
        }
        L10nKey::SettingsFilesShowHidden => "隠しファイルを表示",
        L10nKey::SettingsFilesShowHiddenDesc => {
            ".git や .env など、名前がドットで始まるファイルとフォルダをファイルツリーと名前検索に表示します。"
        }
        L10nKey::SettingsSearchFilesShowHiddenKeywords => {
            "隠しファイル ドットファイル ファイルツリー 表示 hidden dotfiles"
        }
        L10nKey::EditorGoToLinePlaceholder => "行番号、または 行:列（1–{total}）",
        L10nKey::EditorGoToSymbolAction => "エディタ内のシンボルへ移動…",
        L10nKey::EditorNavigateBack => "戻る",
        L10nKey::EditorNavigateForward => "進む",
        L10nKey::EditorSplitRight => "エディタを右に分割",
        L10nKey::EditorFocusLeftGroup => "左のエディタグループにフォーカス",
        L10nKey::EditorFocusRightGroup => "右のエディタグループにフォーカス",
        L10nKey::EditorSplitSameFile => "もう一方のグループで開いています — クリックしてここで編集",
        L10nKey::CmdEditorGoToSymbol => "エディタ: シンボルへ移動…",
        L10nKey::SearchHeadingReferences => "参照",
        L10nKey::SearchSectionThisFile => "このファイル",
        L10nKey::SearchSectionProject => "プロジェクト",
        L10nKey::SearchHeadingDefinitions => "定義",
        L10nKey::CmdEditorGoBack => "エディタ: 戻る",
        L10nKey::CmdEditorGoForward => "エディタ: 進む",
        L10nKey::CmdEditorSplitRight => "エディタ: 右に分割",
        L10nKey::EditorSaveAs => "名前を付けて保存",
        L10nKey::EditorSaveAsAction => "名前を付けて保存…",
        L10nKey::EditorSaveAsPlaceholder => "保存先のフルパス",
        L10nKey::EditorReplaceExisting => "「{path}」はすでに存在します。置き換えますか？",
        L10nKey::EditorReplace => "置き換え",
        L10nKey::EditorNewFile => "新規ファイル",
        L10nKey::EditorOrphanAdopted => "閉じたタブから未保存の「{name}」をここに移しました",
        L10nKey::EditorFileDeletedOnDisk => "このファイルはディスク上で削除されました",
        L10nKey::EditorIndentSpaces => "スペース: {n}",
        L10nKey::EditorIndentTabs => "タブ幅: {n}",
        L10nKey::LspGoToDefinition => "定義へ移動",
        L10nKey::LspQuickFix => "クイックフィックス…",
        L10nKey::LspFormatDocument => "ドキュメントのフォーマット",
        L10nKey::LspRenameSymbol => "シンボル名を変更",
        L10nKey::LspRenameSymbolAction => "シンボル名を変更…",
        L10nKey::LspRenamePlaceholder => "{name} の新しい名前",
        L10nKey::LspRenameFailed => "{name} の名前を変更できませんでした",
        L10nKey::LspServerMissing => "{name} 未インストール",
        L10nKey::LspServerStarting => "{name} 起動中…",
        L10nKey::LspServerDown => "{name} 停止",
        L10nKey::LspProblemsTooltip => "エラー {errors} 件、警告 {warnings} 件",
        L10nKey::SearchTabLocations => "場所",
        L10nKey::SearchPlaceholderLocations => "見つかった場所を絞り込む…",
        L10nKey::SearchLocationsNone => "見つかりませんでした",
        L10nKey::LspFindReferences => "すべての参照を検索",
        L10nKey::PanelInfoTitle => "情報",
        L10nKey::PanelFilesTitle => "ファイル",
        L10nKey::PanelNoSession => "アクティブなセッションがありません",
        L10nKey::PanelNoSessionHint => {
            "タブを開くと、そのシェル、ディレクトリ、プロセスがここに表示されます"
        }
        L10nKey::PanelSessionSubtitle => "セッション",
        L10nKey::PanelProcessesSubtitle => "プロセス",
        L10nKey::PanelProcessesTotal => "合計",
        L10nKey::PanelPortsSubtitle => "ポート",
        L10nKey::PanelLatency => "遅延",
        L10nKey::PanelPortsUnsupported => "リモートの tty7-server が古く、ポートを列挙できません。",
        L10nKey::PanelPortsProbeFailed => {
            "このペインが何をリッスンしているか確認できませんでした。"
        }
        L10nKey::PanelPortsRestricted => {
            "他のユーザーで動いているプロセスがあり、そのポートは見えません。"
        }
        L10nKey::PanelPortsEmpty => "転送中のポートはありません",
        L10nKey::PortAutoForwarded => "リモートの :{port} は http://localhost:{local} で開けます",
        L10nKey::PanelCwd => "作業ディレクトリ",
        L10nKey::PanelPane => "ペイン",
        L10nKey::PanelShell => "シェル",
        L10nKey::PanelSsh => "ssh",
        L10nKey::PanelRevealInFinder => "Finder で表示",
        L10nKey::PanelOpenFolder => "フォルダを開く",
        L10nKey::PanelOpenInBrowser => "ブラウザで開く",
        L10nKey::ScmCommitStaged => "ステージ済みをコミット",
        // 「{n}時」は時刻に読めるので「時間」のまま。
        L10nKey::ScmCheckoutBranch => "チェックアウト…",
        L10nKey::ScmSearchBranches => "ブランチを検索…",
        L10nKey::ScmStashAndSwitch => "スタッシュして切り替え",
        L10nKey::ScmCommitDetailTitle => "コミット",
        L10nKey::ScmResetToCommit => "このコミットにリセット",
        L10nKey::WindowStop => "停止",
        L10nKey::WindowDelete => "削除",
        L10nKey::WindowThisWorkspace => "このワークスペース",
        L10nKey::WindowConfirmTitle => "ワークスペース「{name}」を{verb}しますか？",
        L10nKey::WindowStopUnreachable => {
            "そのマシンに到達できませんでした。そこでまだ実行中のシェルはすべて終了します"
        }
        L10nKey::WindowDeleteUnreachable => {
            "そのマシンに到達できませんでした。そこでまだ実行中のシェルはすべて終了し、レイアウトは消去されます"
        }
        L10nKey::WindowStopShells => "{count} 個の実行中シェルが終了します",
        L10nKey::WindowDeleteShells => "{count} 個の実行中シェルが終了し、レイアウトが消去されます",
        L10nKey::DiffChangedFiles => "変更されたファイル {count} 個",
        L10nKey::DiffUntrackedCount => " · 未追跡 {count} 件",
        L10nKey::DiffMoreFiles => {
            "… さらに変更されたファイル {count} 個 — ターミナルで `git diff` を実行して確認してください"
        }
        L10nKey::DiffUntrackedHeader => "未追跡ファイル ({count})",
        L10nKey::DiffMoreUntracked => {
            "… さらに {count} 個 — ターミナルで `git status` を実行して確認してください"
        }
        L10nKey::DiffUntrackedSummary => "未追跡 {count}",
        L10nKey::HomeTimeJustNow => "たった今",
        L10nKey::HomeTimeMinutesAgo => "{count} 分前",
        L10nKey::HomeTimeHourAgo => "1 時間前",
        L10nKey::HomeTimeHoursAgo => "{count} 時間前",
        L10nKey::HomeTimeYesterday => "昨日",
        L10nKey::HomeTimeDaysAgo => "{count} 日前",
        L10nKey::HomeTimeWeeksAgo => "{count} 週間前",
        L10nKey::HomeTimeMonthsAgo => "{count} か月前",
        L10nKey::HomeTimeOverYearAgo => "1 年以上前",
        L10nKey::HomeReopenNamed => "「{name}」をもう一度開く",
        L10nKey::RemoteActionTakeBack => "取り戻す",
        L10nKey::PaneLeasedBy => "{by} で使用中（その画面サイズで表示）",
        L10nKey::RemoteInstallShaLabel => "SHA-256",
        L10nKey::SwitcherThisWindow => "このウィンドウ",
        L10nKey::SwitcherOpen => "開く",
        L10nKey::SwitcherEditHost => "ホストを編集…",
        L10nKey::SwitcherSaveAsHost => "SSH ホストとして保存…",
        L10nKey::SshSaveDroppedJumpHost => {
            "踏み台ホストは引き継がれません — 保存済みホストの踏み台は別の保存済みホストである必要があります"
        }
        L10nKey::SwitcherOpenInNewWindow => "新しいウィンドウで開く",
        L10nKey::SwitcherRename => "名前を変更…",
        L10nKey::SwitcherPickAWorkspace => "ワークスペースを選ぶとタブが表示されます",
        L10nKey::SwitcherNoTabs => "このワークスペースにタブはありません",
        L10nKey::SwitcherNoTabMatch => "一致するタブがありません",
        L10nKey::SwitcherOrphanPanes => {
            "バックグラウンドペイン — どのウィンドウにも属さずに実行中のシェル:"
        }
        L10nKey::SwitcherTabCount => "{n} 個のタブ",
        L10nKey::SwitcherTabCountOne => "1 個のタブ",
        L10nKey::SwitcherActiveTab => "現在",
        L10nKey::SwitcherHoldToSwitch => "Tab で移動 · 離して切り替え",
        L10nKey::SwitcherTabToCrossColumns => "Tab で列を移動",
        L10nKey::SwitcherHintNavigate => "移動",
        L10nKey::SwitcherHintOpen => "開く",
        L10nKey::SearchHintNextScope => "次のスコープ",
        L10nKey::PanelFilesNameMatches => "ファイル名",
        L10nKey::PanelSearchInContents => "ファイルの内容",
        L10nKey::SwitcherHintNewWindow => "新しいウィンドウ",
        L10nKey::SwitcherLocalHost => "ローカル",
        L10nKey::SwitcherFormName => "名前",
        L10nKey::SwitcherFormNamePlaceholder => "ワークスペース名",
        L10nKey::SwitcherFormBack => "戻る",
        L10nKey::SwitcherFormCreate => "作成",
        L10nKey::SshPromptPasswordFor => "{user}@{host} のパスワード",
        L10nKey::SshPromptPassphraseFor => "{key_path} のパスフレーズ",
        L10nKey::SshPromptTwoFactor => "二要素認証",
        L10nKey::SshPromptUnknownHost => "未知のホスト {host}",
        L10nKey::SshPromptHostKeyChanged => {
            "ホストキーが変更されました — 中間者攻撃の可能性があります"
        }
        L10nKey::SshPromptHostKeyChangedBody => {
            "ホストキーが以前に信頼したものと異なります。攻撃の可能性があります"
        }
        L10nKey::SshPromptConnect => "接続",
        L10nKey::SshPromptUnlock => "ロック解除",
        L10nKey::SshPromptSubmit => "送信",
        L10nKey::IoDenied => "権限がありません。",
        L10nKey::IoGone => "もう存在しません。",
        L10nKey::IoNoSpace => "ディスクに空き容量がありません。",
        L10nKey::IoReadOnly => "その場所は読み取り専用です。",
        L10nKey::IoBusy => "他のプログラムが使用中です。",
        L10nKey::IoTimedOut => "時間内に応答がありませんでした。",
        L10nKey::TreeWindowOpenedEmpty => {
            "サーバーがこのウィンドウのタブを渡さなかったため、空のまま開きました。失われたものはなく、応答すれば戻ります。戻らない場合はコマンドパレットの「tty7 server を再起動」を実行してください"
        }
        L10nKey::CmdGroupTabsPanes => "タブとペイン",
        L10nKey::CmdGroupWorkspaces => "ワークスペース",
        L10nKey::CmdGroupView => "表示",
        L10nKey::CmdGroupGit => "Git",
        L10nKey::CmdGroupTerminal => "ターミナル",
        L10nKey::CmdGroupSsh => "SSH",
        L10nKey::CmdGroupApplication => "アプリケーション",
        L10nKey::CmdNewTab => "新しいタブ",
        L10nKey::CmdNewWindow => "新しいウィンドウ",
        L10nKey::CmdNewGroup => "新規グループ",
        L10nKey::CmdNewGroupSubtitle => "サイドバーに空の固定グループを作成",
        L10nKey::CmdOpenFolderAsGroup => "フォルダをグループとして開く…",
        L10nKey::CmdOpenFolderAsGroupSubtitle => "フォルダを固定し、そこで開いたタブをまとめる",
        L10nKey::CmdRenameTab => "タブの名前を変更…",
        L10nKey::CmdSplitRight => "右に分割",
        L10nKey::CmdSplitDown => "下に分割",
        L10nKey::CmdZoomPane => "ペインを拡大",
        L10nKey::CmdNextPane => "次のペイン",
        L10nKey::CmdPreviousPane => "前のペイン",
        L10nKey::CmdFocusPaneLeft => "左のペインにフォーカス",
        L10nKey::CmdFocusPaneRight => "右のペインにフォーカス",
        L10nKey::CmdFocusPaneUp => "上のペインにフォーカス",
        L10nKey::CmdFocusPaneDown => "下のペインにフォーカス",
        L10nKey::CmdResizePaneLeft => "ペインを左にリサイズ",
        L10nKey::CmdResizePaneRight => "ペインを右にリサイズ",
        L10nKey::CmdResizePaneUp => "ペインを上にリサイズ",
        L10nKey::CmdResizePaneDown => "ペインを下にリサイズ",
        L10nKey::CmdSwapPaneNext => "次のペインと入れ替え",
        L10nKey::CmdSwapPanePrevious => "前のペインと入れ替え",
        L10nKey::CmdNextTab => "次のタブ",
        L10nKey::CmdPreviousTab => "前のタブ",
        L10nKey::CmdMoveTabLeft => "タブを左へ移動",
        L10nKey::CmdMoveTabRight => "タブを右へ移動",
        L10nKey::CmdRecentTabSwitcher => "最近のタブを切り替える",
        L10nKey::CmdRecentTabSwitcherReverse => "最近のタブを切り替える（逆順）",
        L10nKey::CmdCopyWorkingDirectory => "作業ディレクトリをコピー",
        L10nKey::CmdCopyPaneAddress => "ペインアドレスをコピー",
        L10nKey::CmdCopyPaneAddressSubtitle => {
            "フォーカス中ペインの %id（tty7 send/capture にそのまま貼れる）"
        }
        L10nKey::CmdHibernateTab => "タブを休止",
        L10nKey::CmdHibernateTabSubtitle => "プロセスを停止してメモリを解放。選択すると復帰",
        L10nKey::CmdClosePaneTab => "ペイン / タブを閉じる",
        L10nKey::CmdCloseWindow => "ウィンドウを閉じる",
        L10nKey::CmdCloseWindowSubtitle => "シェルは実行を継続",
        L10nKey::CmdCloseOtherTabs => "他のタブを閉じる",
        L10nKey::CmdCloseTabsToTheRight => "右側のタブを閉じる",
        L10nKey::CmdReopenClosedTab => "閉じたタブをもう一度開く",
        L10nKey::CmdNewWorkspace => "新しいワークスペース…",
        L10nKey::CmdSwitchWorkspace => "ワークスペースを切り替える…",
        L10nKey::CmdRenameWorkspace => "ワークスペースの名前を変更…",
        L10nKey::CmdStopWorkspace => "ワークスペースを停止…",
        L10nKey::CmdStopWorkspaceSubtitle => "シェルを終了し、レイアウトを保持",
        L10nKey::CmdDeleteWorkspace => "ワークスペースを削除…",
        L10nKey::CmdDeleteWorkspaceSubtitle => "シェルを終了し、レイアウトを消去",
        L10nKey::CmdShowLeftSidebar => "左サイドバーを表示",
        L10nKey::CmdHideLeftSidebar => "左サイドバーを非表示",
        L10nKey::CmdHideRightPanel => "右パネルを非表示",
        L10nKey::CmdShowRightPanel => "右パネルを表示",
        L10nKey::CmdShowCodePanel => "コードパネルを表示",
        L10nKey::CmdTabBarMoveToTop => "タブバー: 上部へ移動",
        L10nKey::CmdTabBarMoveToLeftSidebar => "タブバー: 左サイドバーへ移動",
        L10nKey::CmdRightPanelInfo => "右パネル: 情報",
        L10nKey::CmdRightPanelFiles => "右パネル: ファイル",
        L10nKey::CmdRightPanelSearch => "右パネル: 検索",
        L10nKey::CmdChangeTheme => "テーマを変更…",
        L10nKey::CmdResetFontSize => "フォントサイズをリセット",
        L10nKey::CmdEnterFullScreen => "全画面表示",
        L10nKey::CmdDocumentDock => "ドキュメント: ターミナルの隣にドック",
        L10nKey::CmdDocumentFill => "ドキュメント: ウィンドウ全体",
        L10nKey::CmdToggleDocumentFill => "ドキュメントのフィル / ドックを切り替え",
        L10nKey::CmdDocumentWidthThird => "ドキュメント: 幅3分の1",
        L10nKey::CmdDocumentWidthHalf => "ドキュメント: 幅半分",
        L10nKey::CmdDocumentWidthTwoThirds => "ドキュメント: 幅3分の2",
        L10nKey::CmdToggleDocumentPreview => "ドキュメント: Markdown プレビューを切り替え",
        L10nKey::CmdToggleDocumentWrap => "ドキュメント: 折り返しを切り替え",
        L10nKey::CmdEditorTransformUppercase => "ドキュメント: 大文字に変換",
        L10nKey::CmdEditorTransformLowercase => "ドキュメント: 小文字に変換",
        L10nKey::CmdEditorTransformTitleCase => "ドキュメント: 単語の先頭を大文字に変換",
        L10nKey::CmdEditorTrimTrailingWhitespace => "ドキュメント: 末尾の空白を削除",
        L10nKey::CmdEditorJoinLines => "ドキュメント: 行を結合",
        L10nKey::CmdEditorRemoveSurroundingBrackets => "ドキュメント: 外側の括弧を削除",
        L10nKey::CmdClearScrollback => "スクロールバックをクリア",
        L10nKey::CmdFindInTerminal => "ターミナル内を検索…",
        L10nKey::CmdFindNext => "次を検索",
        L10nKey::CmdFindPrevious => "前を検索",
        L10nKey::CmdCopy => "コピー",
        L10nKey::CmdCut => "切り取り",
        L10nKey::CmdPaste => "貼り付け",
        L10nKey::CmdAlternatePaste => "貼り付け（全画面アプリを除く）",
        L10nKey::CmdSelectAll => "すべて選択",
        L10nKey::CmdSshAddConnection => "SSH: 接続を追加…",
        L10nKey::CmdSshManageProfiles => "SSH: プロファイルを管理…",
        L10nKey::CmdSshReconnect => "SSH: 再接続",
        L10nKey::CmdSshRemoteFiles => "SSH: リモートファイル",
        L10nKey::CmdSshPortForwarding => "SSH: ポートフォワーディング",
        L10nKey::CmdSshSaveConnection => "SSH: この接続をホストとして保存…",
        L10nKey::CmdSshSaveConnectionSubtitle => "この接続を保存済みホストとして残します",
        L10nKey::CmdSshConnectWithInput => "SSH: {input} に接続",
        L10nKey::CmdSettings => "設定…",
        L10nKey::CmdKeyboardShortcuts => "キーボードショートカット",
        L10nKey::CmdAboutTty7 => "tty7 について",
        L10nKey::CmdCheckForUpdates => "アップデートを確認…",
        L10nKey::CmdDocumentation => "ドキュメント",
        L10nKey::CmdJoinDiscord => "Discord に参加",
        L10nKey::CmdReportIssue => "問題を報告…",
        L10nKey::CmdQuitTty7 => "tty7 を終了",
        L10nKey::CmdQuitTty7Subtitle => "サーバーを停止し、実行中のすべてのシェルを終了",
        L10nKey::CmdQuickConnect => "「{target}」に接続",
        L10nKey::CmdQuickConnectSaveProfile => "「{target}」をプロファイルとして保存…",
        L10nKey::CmdRecent => "最近",
        L10nKey::ConfigQuarantinedStartup => {
            "config.json を解析できませんでした。デフォルト設定で実行しており、内容は config.json.corrupt として残しました。直せば自動で再読み込みされます。それまで設定の変更は保存されません"
        }
        L10nKey::ConfigQuarantinedReload => {
            "編集された config.json を解析できませんでした。実行中の設定を保持し、内容は config.json.corrupt として残しました。直せば自動で再読み込みされます。それまでに設定を保存すると上書きされます"
        }
        L10nKey::ConfigUnreadableStartup => {
            "config.json を読み込めませんでした。デフォルト設定で実行しており、ファイルはそのままです。権限か内容を直せば自動で再読み込みされます。それまで設定の変更は保存されません"
        }
        L10nKey::ConfigUnreadableReload => {
            "config.json を読み込めませんでした。実行中の設定を保持し、ファイルもそのままです。権限か内容を直せば自動で再読み込みされます。それまでに設定を保存すると上書きされます"
        }
        L10nKey::AppReopenTabFailed => "タブを開き直せませんでした: ターミナルが起動しませんでした",
        L10nKey::AppOpenTerminalFailed => "ターミナルを開けませんでした: {error}",
        L10nKey::AppTabsNotRestored => "前回のタブ {count} 個を開き直せませんでした",
        L10nKey::AppFullscreenEntered => "全画面表示 — 解除するには {key}",
        L10nKey::AppFullscreenEnteredNoKey => {
            "全画面表示 — 解除するまでウィンドウボタンは非表示です"
        }
        L10nKey::LaunchWorkspacesLeftRunning => {
            "このウィンドウだけを復元しました — あと {count} 個のワークスペースがバックグラウンドで実行中です。サイドバーから開き直せます。"
        }
        L10nKey::AppSshConnectionFailed => "SSH 接続に失敗しました: {error}",
        L10nKey::AppSshReconnectFailed => "SSH 再接続に失敗しました: {error}",
        L10nKey::AppSplitPaneFailed => "ペインを分割できませんでした: {error}",
        L10nKey::PaneDragHandleTooltip => "ドラッグしてこのペインを移動",
        L10nKey::AppCmdShellTitle => "Shell: {title}",
        L10nKey::AppPlaceholderDescription => "説明",
        L10nKey::AppPlaceholderLoginShell => "ログインシェル",
        L10nKey::AppPlaceholderNone => "なし",
        L10nKey::AppPlaceholderOpenInDefaultApp => "デフォルトのアプリで開く",
        L10nKey::AppThemeColorBackground => "背景",
        L10nKey::AppThemeColorForeground => "前景",
        L10nKey::AppThemeColorAccent => "アクセント",
        L10nKey::AppThemeColorCursor => "カーソル",
        L10nKey::AppThemeColorSelection => "選択範囲",
        L10nKey::AppThemeAnsiBlack => "黒",
        L10nKey::AppThemeAnsiRed => "赤",
        L10nKey::AppThemeAnsiGreen => "緑",
        L10nKey::AppThemeAnsiYellow => "黄",
        L10nKey::AppThemeAnsiBlue => "青",
        L10nKey::AppThemeAnsiMagenta => "マゼンタ",
        L10nKey::AppThemeAnsiCyan => "シアン",
        L10nKey::AppThemeAnsiWhite => "白",
        L10nKey::AppThemeAnsiBrightBlack => "明るい黒",
        L10nKey::AppThemeAnsiBrightRed => "明るい赤",
        L10nKey::AppThemeAnsiBrightGreen => "明るい緑",
        L10nKey::AppThemeAnsiBrightYellow => "明るい黄",
        L10nKey::AppThemeAnsiBrightBlue => "明るい青",
        L10nKey::AppThemeAnsiBrightMagenta => "明るいマゼンタ",
        L10nKey::AppThemeAnsiBrightCyan => "明るいシアン",
        L10nKey::AppThemeAnsiBrightWhite => "明るい白",
        L10nKey::AppKeybindingDisplacedNote => {
            "{action} が {previous} からショートカットを奪いました。{previous} は現在未設定です"
        }
        L10nKey::AppLocalServerName => "ローカルサーバー",
        L10nKey::AppSshParseUnbalancedQuotes => "SSH コマンド内の引用符が閉じていません",
        L10nKey::AppSshParseNoRemoteCommands => "ここではリモートコマンドをサポートしていません",
        L10nKey::AppSshParseFlagNeedsValue => "-{flag} には値が必要です",
        L10nKey::AppSshParseInvalidPort => "無効なポート「{value}」",
        L10nKey::AppSshParseUnsupportedOption => "サポートされていないオプション「{option}」",
        L10nKey::AppSshParseEnterHost => "接続先のホストを入力してください",
        L10nKey::AppSshParseBadHost => "ホスト「{host}」を解析できません",
        L10nKey::AppMenuMinimize => "最小化",
        L10nKey::AppMenuZoom => "ズーム",
        L10nKey::SettingsFontDefault => "デフォルト（メインに合わせる）",
        L10nKey::SettingsUiFontDefault => "デフォルト（システム UI フォント）",
        L10nKey::ForwardDescriptionPlaceholder => "用途",
        L10nKey::SettingsShellDefaultLoginShell => "あなたのログインシェル",
        L10nKey::SftpErrorUnsafeRemoteName => "安全でないリモート名 {name} を拒否しました",
        L10nKey::SftpErrorNoFreeLocalName => {
            "ダウンロードフォルダに {name} の空き名がありません。古いコピーを移動または削除してください"
        }
        L10nKey::SftpReplaceTitle => "既にあるファイルを置き換えますか？",
        L10nKey::SftpReplaceBody => {
            "{names} はこのフォルダに既に存在します。アップロードすると上書きされます。"
        }
        L10nKey::Replace => "置き換える",
        L10nKey::SftpErrorInvalidOctalMode => "無効な 8 進数モードです",
        L10nKey::PaneRestoredScreenBanner => {
            "復元された画面 — 以下は新しいシェルで、これより上のものは動いていません"
        }
        L10nKey::SettingsPerPaneHistory => "ペインごとにコマンド履歴を分離",
        L10nKey::SettingsPerPaneHistoryDescription => "↑ はこのペインの履歴だけ（bash、zsh）",
        L10nKey::IntegrationNoticeBlocked => {
            "“{wrapper}”がこのペインのシェルレポートを横取りしているため、インライン補完と Ctrl+R メニューは使えません。シェル独自の履歴検索は引き続き使えます。"
        }
        L10nKey::IntegrationNoticeNotEngaged => {
            "このペインでは tty7 シェル統合が有効になっておらず、インライン補完と Ctrl+R メニューは使えません。よくある原因は、独自の引数で起動したシェル、PTY ラッパー、未対応のシェルです。"
        }
        L10nKey::PaneTitleProcessExited => "{title} — プロセスが終了しました",
        L10nKey::LoopbackForwardFailed => ":{port} を転送できませんでした — {error}",
        L10nKey::CursorShapeBlock => "ブロック",
        L10nKey::CursorShapeBar => "バー",
        L10nKey::CursorShapeUnderline => "下線",
        L10nKey::PromptCursorShapeFollow => "追従",
        L10nKey::PaletteTryDifferentSearch => "別のキーワードを試してください。",
        L10nKey::CompletionListingRemote => "リモートを一覧しています…",
        L10nKey::CompletionRemoteListingFailed => "リモートの一覧に失敗しました — {error}",
        L10nKey::PanelMoreChangedFiles => {
            "… さらに変更されたファイル {count} 個 — 表示するには `git diff` を実行してください"
        }
        L10nKey::ScmFilesChanged => "{count} 個のファイルが変更されました",
        L10nKey::ScmStagedFileCount => "{count} 個のファイルがステージされました",
        L10nKey::AppMenuAbout => "tty7 について",
        L10nKey::AppMenuCheckForUpdates => "アップデートを確認…",
        L10nKey::AppMenuSettings => "設定…",
        L10nKey::AppMenuServices => "サービス",
        L10nKey::AppMenuHideApp => "tty7 を非表示",
        L10nKey::AppMenuHideOthers => "ほかを非表示",
        L10nKey::AppMenuShowAll => "すべて表示",
        L10nKey::AppMenuQuit => "tty7 を終了",
        L10nKey::AppMenuFile => "ファイル",
        L10nKey::AppMenuEdit => "編集",
        L10nKey::AppMenuView => "表示",
        L10nKey::AppMenuWindow => "ウィンドウ",
        L10nKey::AppMenuHelp => "ヘルプ",
        L10nKey::AppMenuNewTab => "新規タブ",
        L10nKey::AppMenuNewWorkspace => "新規ワークスペース…",
        L10nKey::AppMenuSplitRight => "右に分割",
        L10nKey::AppMenuSplitDown => "下に分割",
        L10nKey::AppMenuRenameTab => "タブの名前を変更…",
        L10nKey::AppMenuCopyWorkingDirectory => "作業ディレクトリをコピー",
        L10nKey::AppMenuCopyPaneAddress => "ペインアドレスをコピー",
        L10nKey::AppMenuClosePaneTab => "閉じる",
        L10nKey::AppMenuCloseOtherTabs => "他のタブを閉じる",
        L10nKey::AppMenuCloseTabsRight => "右側のタブを閉じる",
        L10nKey::AppMenuReopenClosedTab => "閉じたタブをもう一度開く",
        L10nKey::AppMenuRenameWorkspace => "ワークスペースの名前を変更…",
        L10nKey::AppMenuStopWorkspace => "ワークスペースを停止…",
        L10nKey::AppMenuDeleteWorkspace => "ワークスペースを削除…",
        L10nKey::AppMenuUndo => "元に戻す",
        L10nKey::AppMenuRedo => "やり直す",
        L10nKey::AppMenuCut => "切り取り",
        L10nKey::AppMenuCopy => "コピー",
        L10nKey::AppMenuPaste => "貼り付け",
        L10nKey::AppMenuSelectAll => "すべて選択",
        L10nKey::AppMenuFind => "検索…",
        L10nKey::AppMenuFindNext => "次を検索",
        L10nKey::AppMenuFindPrevious => "前を検索",
        L10nKey::AppMenuSearchEverywhere => "どこでも検索…",
        L10nKey::AppMenuIncreaseFontSize => "フォントサイズを拡大",
        L10nKey::AppMenuDecreaseFontSize => "フォントサイズを縮小",
        L10nKey::AppMenuResetFontSize => "フォントサイズをリセット",
        L10nKey::AppMenuLeftSidebar => "左サイドバー",
        L10nKey::AppMenuRightPanel => "右パネル",
        L10nKey::AppMenuCodePanel => "コードパネル",
        L10nKey::AppMenuTabBarPosition => "タブバーの位置",
        L10nKey::AppMenuFocusNextPane => "次のペインにフォーカス",
        L10nKey::AppMenuFocusPreviousPane => "前のペインにフォーカス",
        L10nKey::AppMenuZoomPane => "ペインを拡大",
        L10nKey::AppMenuUnzoomPane => "ペインの拡大を解除",
        L10nKey::AppMenuClearScrollback => "スクロールバックをクリア",
        L10nKey::AppMenuOpenLink => "開く",
        L10nKey::AppMenuOpenLinkWithDefaultApp => "既定のアプリで開く",
        L10nKey::AppMenuRevealInFinder => "Finder に表示",
        L10nKey::AppMenuRevealInFolder => "含まれるフォルダーを開く",
        L10nKey::AppMenuCopyLinkPath => "パスをコピー",
        L10nKey::AppMenuDocumentation => "tty7 ドキュメント",
        L10nKey::AppMenuKeyboardShortcuts => "キーボードショートカット",
        L10nKey::AppMenuJoinDiscord => "Discord に参加",
        L10nKey::AppMenuReportIssue => "問題を報告…",
        L10nKey::WindowUntitled => "無題",
        L10nKey::TrayShowTty7 => "tty7 を表示",
        L10nKey::TrayNotifications => "通知",
        L10nKey::NotifyCommandFinished => "コマンドが {secs} 秒で完了しました",
        L10nKey::NotifyCommandFinishedWithCommand => "{command} — {secs} 秒で完了しました",
        L10nKey::TabTooltipMore => "その他",
        L10nKey::TabTooltipShowSidebar => "サイドバーを表示",
        L10nKey::TabTooltipHideSidebar => "サイドバーを非表示",
        L10nKey::TabTooltipHideDetailPanel => "詳細パネルを非表示",
        L10nKey::TabTooltipShowDetailPanel => "詳細パネルを表示",
        L10nKey::TabTooltipZoomed => "ペインを拡大中 — 他のペインは非表示",
        L10nKey::PaneZoomedBadge => "拡大中 · {count} 個中 1 個のペイン",
        L10nKey::TabMenuLocalShells => "ローカル",
        L10nKey::TabMenuAddHost => "SSH ホストを追加…",
        L10nKey::TabMenuAllHosts => "すべての SSH ホスト…",
        L10nKey::TabMenuOtherShells => "その他のシェル…",
        L10nKey::TabMenuSplitHint => "{key} を押しながら選ぶと分割",
        L10nKey::TabUnnamedShell => "シェル {n}",
        L10nKey::ShellDefault => "デフォルト",
        L10nKey::SidebarUngroupedGroup => "未分類",
        L10nKey::SidebarMoveToGroup => "グループへ移動",
        L10nKey::SidebarNewGroup => "新規グループ…",
        L10nKey::SidebarRemoveFromGroup => "グループから外す",
        L10nKey::SidebarNewGroupName => "新規グループ",
        L10nKey::SidebarRenameGroup => "グループ名を変更",
        L10nKey::SidebarPinGroup => "グループを固定",
        L10nKey::SidebarUnpinGroup => "固定を解除",
        L10nKey::SidebarPinnedFolderMark => "固定されたフォルダ",
        L10nKey::SidebarPinnedGroupMark => "固定されたグループ",
        L10nKey::SidebarGroupNewTab => "新規タブ",
        L10nKey::SidebarSetGroupFolder => "フォルダを設定…",
        L10nKey::SidebarUseCurrentTabFolder => "現在のタブのフォルダを使用",
        L10nKey::SidebarClearGroupFolder => "フォルダを解除",
        L10nKey::SidebarDeleteGroup => "グループを削除",
        L10nKey::SidebarDropToPin => "ここにドロップして固定",
        L10nKey::TabContextCloseTab => "タブを閉じる",
        L10nKey::TerminalContextClear => "クリア",
        L10nKey::TabContextCloseTabsBelow => "下のタブを閉じる",
        L10nKey::TabContextHibernate => "休止",
        L10nKey::TabContextWake => "復帰",
        L10nKey::TabTooltipAsleep => "休止中 — 選択すると復帰",
        L10nKey::TabWakeFailed => "タブを復帰できませんでした：どのペインも起動できません",
        L10nKey::CmdCopyRaw => "そのままコピー",
        L10nKey::SettingsSearchCopyJoinWrappedKeywords => {
            "クリップボード コピー 折り返し 行 結合 clipboard copy wrap unwrap join lines claude raw"
        }
        L10nKey::SettingsCopyJoinWrapped => "コピー時に折り返し行をつなげる",
        L10nKey::SettingsCopyJoinWrappedDesc => {
            "Claude Code のペインで、Claude が画面端で折り返した行をつなげ、段落を 1 行として貼り付けます。⌘⌥C または「そのままコピー」で表示どおりにコピーします"
        }
    })
}

pub fn translate_variant_ja(key: L10nKey, branch: &'static str) -> Option<&'static str> {
    let res = match (key, branch) {
        (L10nKey::SettingsMatchCount, "zero") => "0 件",
        (L10nKey::SettingsMatchCount, "one") => "1 件",
        (L10nKey::SettingsMatchCount, "other") => "{count} 件",
        (L10nKey::PanelSearchResultCount, "zero") => "0 件",
        (L10nKey::PanelSearchResultCount, "one") => "1 件",
        (L10nKey::PanelSearchResultCount, "other") => "{count} 件",
        (L10nKey::PanelSearchFileCount, "zero") => "0 個のファイル",
        (L10nKey::PanelSearchFileCount, "one") => "1 個のファイル",
        (L10nKey::PanelSearchFileCount, "other") => "{count} 個のファイル",
        (L10nKey::SettingsRestoreChanged, "zero") => "変更を戻す",
        (L10nKey::SettingsRestoreChanged, "one") => "変更した 1 件を戻す",
        (L10nKey::SettingsRestoreChanged, "other") => "変更した {count} 件を戻す",
        (L10nKey::SettingsMoreHosts, "zero") => "ほかのホストはありません",
        (L10nKey::SettingsMoreHosts, "one") => "ほかに 1 台のホスト",
        (L10nKey::SettingsMoreHosts, "other") => "ほかに {count} 台のホスト",
        (L10nKey::SettingsDeleteProfileCascade, "one") => {
            "{endpoint} を参照しているリモートワークスペースのエントリが 1 件あり、\
             プロファイルと一緒にこのコンピュータから削除されます。リモートマシン上のセッションは\
             維持され、新しいプロファイルで接続すればワークスペース一覧に再表示されます。"
        }
        (L10nKey::SettingsDeleteProfileCascade, "other") => {
            "{endpoint} を参照しているリモートワークスペースのエントリが {count} 件あり、\
             プロファイルと一緒にこのコンピュータから削除されます。リモートマシン上のセッションは\
             維持され、新しいプロファイルで接続すればワークスペース一覧に再表示されます。"
        }
        (L10nKey::SettingsAliasesLinked, "zero") => "エイリアスはまだリンクされていません",
        (L10nKey::SettingsAliasesLinked, "one") => "エイリアス 1 件がリンクされています",
        (L10nKey::SettingsAliasesLinked, "other") => "エイリアス {count} 件がリンクされています",
        (L10nKey::SettingsImportSummary, "zero") => {
            "新しいホストはありません — {updated} 件を更新、{unchanged} 件は変更なし"
        }
        (L10nKey::SettingsImportSummary, "one") => {
            "ホスト 1 件を追加 — {updated} 件を更新、{unchanged} 件は変更なし"
        }
        (L10nKey::SettingsImportSummary, "other") => {
            "ホスト {count} 件を追加 — {updated} 件を更新、{unchanged} 件は変更なし"
        }
        (L10nKey::SettingsImportIgnored, "zero") => {
            "ファイル内のすべてのオプションに tty7 側の設定があります"
        }
        (L10nKey::SettingsImportIgnored, "one") => {
            "tty7 に設定のないオプションが 1 件あり、ファイルに残されています: {options}"
        }
        (L10nKey::SettingsImportIgnored, "other") => {
            "tty7 に設定のないオプションが {count} 件あり、ファイルに残されています: {options}"
        }
        (L10nKey::SettingsRulesOpenedWithConnection, "zero") => "接続と同時に開くルール 0 件",
        (L10nKey::SettingsRulesOpenedWithConnection, "one") => "接続と同時に開くルール 1 件",
        (L10nKey::SettingsRulesOpenedWithConnection, "other") => {
            "接続と同時に開くルール {count} 件"
        }
        (L10nKey::SettingsOfflineMachines, "zero") => {
            "未接続の保存済みマシンはもうありません — いずれかでワークスペースを開くと、そこにフックをインストールできます"
        }
        (L10nKey::SettingsOfflineMachines, "one") => {
            "未接続の保存済みマシンがもう 1 台あります — そのマシンでワークスペースを開くと、そこにフックをインストールできます"
        }
        (L10nKey::SettingsOfflineMachines, "other") => {
            "未接続の保存済みマシンがさらに {count} 台あります — いずれかでワークスペースを開くと、そこにフックをインストールできます"
        }
        (L10nKey::SettingsForgetPasswordSharedBody, "one") => {
            "他にも 1 件のホストプロファイルが {endpoint} を使っているため、その接続でもパスワードの再入力が必要になります"
        }
        (L10nKey::SettingsForgetPasswordSharedBody, "other") => {
            "他にも {count} 件のホストプロファイルが {endpoint} を使っているため、それらの接続でもパスワードの再入力が必要になります"
        }
        (L10nKey::SftpReplaceBody, "one") => {
            "{names} はこのフォルダに既に存在します。アップロードすると上書きされます。"
        }
        (L10nKey::SftpReplaceBody, "other") => {
            "{names} はこのフォルダに既に存在します。アップロードすると上書きされます。"
        }
        (L10nKey::CloseTabsTitle, "one") => "1 個のタブを閉じますか？",
        (L10nKey::CloseTabsTitle, "other") => "{count} 個のタブを閉じますか？",
        (L10nKey::AppTabsNotRestored, "one") => "前回のタブ 1 個を開き直せませんでした",
        (L10nKey::AppTabsNotRestored, "other") => "前回のタブ {count} 個を開き直せませんでした",
        (L10nKey::LaunchWorkspacesLeftRunning, "one") => {
            "このウィンドウだけを復元しました — あと 1 個のワークスペースがバックグラウンドで実行中です。サイドバーから開き直せます。"
        }
        (L10nKey::LaunchWorkspacesLeftRunning, "other") => {
            "このウィンドウだけを復元しました — あと {count} 個のワークスペースがバックグラウンドで実行中です。サイドバーから開き直せます。"
        }
        (L10nKey::ScmFilesChanged, "zero") => "変更されたファイルはありません",
        (L10nKey::ScmFilesChanged, "one") => "1 個のファイルが変更されました",
        (L10nKey::ScmFilesChanged, "other") => "{count} 個のファイルが変更されました",
        (L10nKey::ScmStagedFileCount, "zero") => "ステージされた変更はありません",
        (L10nKey::ScmStagedFileCount, "one") => "1 個のファイルがステージされました",
        (L10nKey::ScmStagedFileCount, "other") => "{count} 個のファイルがステージされました",
        (L10nKey::PanelMoreChangedFiles, "zero") => {
            "… さらに変更されたファイル 0 個 — 表示するには `git diff` を実行してください"
        }
        (L10nKey::PanelMoreChangedFiles, "one") => {
            "… さらに変更されたファイル 1 個 — 表示するには `git diff` を実行してください"
        }
        (L10nKey::PanelMoreChangedFiles, "other") => {
            "… さらに変更されたファイル {count} 個 — 表示するには `git diff` を実行してください"
        }
        (L10nKey::DiffChangedFiles, "zero") => "変更されたファイル 0 個",
        (L10nKey::DiffChangedFiles, "one") => "変更されたファイル 1 個",
        (L10nKey::DiffChangedFiles, "other") => "変更されたファイル {count} 個",
        (L10nKey::DiffUntrackedCount, "zero") => " · 未追跡 0 件",
        (L10nKey::DiffUntrackedCount, "one") => " · 未追跡 1 件",
        (L10nKey::DiffUntrackedCount, "other") => " · 未追跡 {count} 件",
        (L10nKey::DiffMoreFiles, "zero") => {
            "… さらに変更されたファイル 0 個 — ターミナルで `git diff` を実行して確認してください"
        }
        (L10nKey::DiffMoreFiles, "one") => {
            "… さらに変更されたファイル 1 個 — ターミナルで `git diff` を実行して確認してください"
        }
        (L10nKey::DiffMoreFiles, "other") => {
            "… さらに変更されたファイル {count} 個 — ターミナルで `git diff` を実行して確認してください"
        }
        (L10nKey::DiffUntrackedHeader, "zero") => "未追跡ファイル (0)",
        (L10nKey::DiffUntrackedHeader, "one") => "未追跡ファイル (1)",
        (L10nKey::DiffUntrackedHeader, "other") => "未追跡ファイル ({count})",
        (L10nKey::DiffMoreUntracked, "zero") => {
            "… さらに 0 個 — ターミナルで `git status` を実行して確認してください"
        }
        (L10nKey::DiffMoreUntracked, "one") => {
            "… さらに 1 個 — ターミナルで `git status` を実行して確認してください"
        }
        (L10nKey::DiffMoreUntracked, "other") => {
            "… さらに {count} 個 — ターミナルで `git status` を実行して確認してください"
        }
        (L10nKey::DiffUntrackedSummary, "zero") => "未追跡 0",
        (L10nKey::DiffUntrackedSummary, "one") => "未追跡 1",
        (L10nKey::DiffUntrackedSummary, "other") => "未追跡 {count}",
        (L10nKey::HomeTimeMinutesAgo, "one") => "1 分前",
        (L10nKey::HomeTimeMinutesAgo, "other") => "{count} 分前",
        (L10nKey::HomeTimeHoursAgo, "one") => "1 時間前",
        (L10nKey::HomeTimeHoursAgo, "other") => "{count} 時間前",
        (L10nKey::HomeTimeDaysAgo, "one") => "1 日前",
        (L10nKey::HomeTimeDaysAgo, "other") => "{count} 日前",
        (L10nKey::HomeTimeWeeksAgo, "one") => "1 週間前",
        (L10nKey::HomeTimeWeeksAgo, "other") => "{count} 週間前",
        (L10nKey::HomeTimeMonthsAgo, "one") => "1 か月前",
        (L10nKey::HomeTimeMonthsAgo, "other") => "{count} か月前",
        (L10nKey::WindowStopShells, "zero") => "レイアウトと作業ディレクトリは消去されます",
        (L10nKey::WindowStopShells, "one") => "実行中のシェル 1 個が終了します",
        (L10nKey::WindowStopShells, "other") => "実行中のシェル {count} 個が終了します",
        (L10nKey::WindowDeleteShells, "zero") => "レイアウトと作業ディレクトリは消去されます",
        (L10nKey::WindowDeleteShells, "one") => {
            "実行中のシェル 1 個が終了し、レイアウトが消去されます"
        }
        (L10nKey::WindowDeleteShells, "other") => {
            "{count} 個の実行中シェルが終了し、レイアウトが消去されます"
        }
        _ => return None,
    };
    Some(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japanese_covers_every_key() {
        assert_eq!(translate_ja(L10nKey::SearchTabs), Some("タブを検索…"));
        assert!(translate_variant_ja(L10nKey::WindowDeleteShells, "other").is_some());
    }
}
