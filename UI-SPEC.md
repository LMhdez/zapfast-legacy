# UI-SPEC.md — Visual Parity, Design Tokens, Components & iPad UX Specification

- **Visual Reference Baseline**: `crmne/zapfast @ c50a0d511930b4b56630b4deaa77449f8dc46d4c` (`src/theme.rs`, `src/ui/*.rs`, `src/demo.rs`)
- **Total Cataloged Visual Surfaces/States**: `76` (`VIS-0001..VIS-0076`)
- **Total Mapped Interaction Flows**: `64` (`UX-0001..UX-0064`)
- **Demo Reference Breakdown (`SPEC-005`)**: `213` distinct `apply_flags` match-arm scenarios (`22` alias arms contributing `+36` alias tokens -> `249` unique flag tokens, reconciled from preliminary `234`) + `12` CLI switches = `261` cataloged tokens; `18` executed Desktop `--demo-shot` PNGs; `0` executed Legacy UI tour behavioral tests (`TASK-0041` / `TEST-0054` OPEN).

## 1. Root Cause of Current Legacy Visual Failures (`VISUAL-DIFF-REPORT.json`)

| Diff ID | Surface | Severity | Desktop Reference | Legacy Current Defect | Disposition |
|---|---|---|---|---|---|
| `VDIFF-01` | Message Bubble Cell (NGMessageCell.m vs conversation.rs) | `CRITICAL` | Structured bubble container: grouped 28pt sender avatar, colored sender header, forwarded ... | NGMessageCell.m is 90 lines w/ single bubbleView + single messageLabel. ZFLLiveBackend.m Z... | `REPLACE_DONOR_CELL` |
| `VDIFF-02` | Window Shell & iPad Split Layout (mod.rs + rail.rs vs UITabBarController) | `CRITICAL` | 52pt left navigation rail + 300-520pt chat list (w/ compact 52pt fold) + fluid conversatio... | Standard Ninegram 4-tab UITabBarController with Telegram chrome, split-view UITableView fo... | `REBUILD_IPAD_SHELL` |
| `VDIFF-03` | Palette & Theme System (21-Role Palette vs NGTheme + patch-live-donor.py) | `HIGH` | 4 built-in themes (WhatsApp Dark/Light + Messages Dark/Light w/ curled tail & blue gradien... | Single hardcoded palette retaining Telegram #2795F0 alongside partial WhatsApp #128C7E / #... | `IMPLEMENT_DESIGN_TOKENS` |
| `VDIFF-04` | Chat Input Bar (conversation.rs composer vs NGChatInputBar.m) | `HIGH` | Pill container (COMPOSER_RADIUS=24) with auto-growing multiline input (1-6 lines), Plus at... | NGChatInputBar.m is 79 lines single-line UITextField + Send button + alert sheet triggers.... | `REPLACE_COMPOSER` |
| `VDIFF-05` | Chat List Filters, Labels & Row Chrome (chats.rs vs NGDialogCell.m) | `HIGH` | Horizontal filter chips (All/Unread/Favorites/Groups/Labels), inline draft indicator, grap... | NGDialogCell shows flat name, snippet, time, unread pill; filter chips and label tags miss... | `UPGRADE_CHAT_LIST` |
| `VDIFF-06` | Rich Media Cards & Pickers (Album, PTV, PTT 64-Bar, 3-Tab Picker) | `CRITICAL` | Inline album grids, round PTV player, 64-bar seekable PTT waveform + speed pill, 2-line do... | Plain text placeholders in bubble + modal ZFLAttachmentPlayer + plain UITableView sticker ... | `BUILD_NATIVE_MEDIA_CARDS` |
| `VDIFF-07` | VoIP Call Stage & Calls History Tab (calls.rs + call.rs) | `HIGH` | Dedicated Calls tab w/ Frequent strip & Call Links; full call stage w/ 56pt dock, draggabl... | Partial overlay ZFLCallViewController lacking group grid, PiP drag, device route picker UI... | `BUILD_CALL_SURFACE` |
| `VDIFF-08` | Frosted Header Shader vs iOS 9 A5 Performance Constraint (glass.rs) | `MODERATE_ADAPTATION` | Desktop WGSL GPU downsample + saturation + blur overlay behind floating top header & day p... | Standard opaque UINavigationBar.... | `APPROVED_ADAPTATION_DISP12` |

## 2. Design Tokens & Semantic Palettes (`DESIGN-TOKENS.json`)

### 2.1 Four Built-In Semantic Palettes

| Token Role | WhatsApp Dark | WhatsApp Light | Messages Dark | Messages Light |
|---|---|---|---|---|
| `window` | `#0b141a` | `#f0f2f5` | `#1e1e1e` | `#ffffff` |
| `panel` | `#111b21` | `#ffffff` | `#262627` | `#f2f2f4` |
| `surface` | `#202c33` | `#f0f2f5` | `#323234` | `#e8e8ea` |
| `surface_hover` | `#2a3942` | `#e6e9ec` | `#3a3a3c` | `#dedee0` |
| `outline` | `#222d34` | `#e9edef` | `#38383a` | `#d8d8dc` |
| `text` | `#e9edef` | `#111b21` | `#f5f5f7` | `#1d1d1f` |
| `secondary` | `#97a5ae` | `#515f67` | `#aeaeb2` | `#5e5e63` |
| `dim` | `#8a989f` | `#636b72` | `#a4a4a9` | `#646469` |
| `accent` | `#00a884` | `#008069` | `#0091ff` | `#0088ff` |
| `danger` | `#f15c6d` | `#ea0038` | `#ff453a` | `#d70015` |
| `chat` | `#0b141a` | `#efeae2` | `#1e1e1e` | `#ffffff` |
| `bubble_in` | `#202c33` | `#ffffff` | `#3b3b3d` | `#e9e9eb` |
| `bubble_out` | `#005c4b` | `#d9fdd3` | `#409cff` | `#5ac8fa` |
| `link` | `#53bdeb` | `#027eb5` | `#64d2ff` | `#0066cc` |
| `read` | `#53bdeb` | `#027eb5` | `#64d2ff` | `#0066cc` |

- **Messages Outgoing Bubble Dynamic Gradient**: Dark `#409cff` -> `#0091ff`; Light `#5ac8fa` -> `#0088ff` (drawn via `CAGradientLayer`).
- **Contrast Guarantees**: Text / Secondary / Dim >= `4.5:1` on surface & bubble fills (`Palette::on_bubble`); Read ticks >= `3.0:1`.
- **Typography (`pt`)**: Heading `22.0`, Message Body (WhatsApp `14.5`, Messages `13.0`), Body/Button `14.0`, Monospace `13.0`, Small `11.5`.
- **Core Layout Metrics (`pt`)**: `ROW_HEIGHT = 68.0`, `TOP_BAR_HEIGHT = 60.0`, `RAIL_WIDTH = 52.0`, `COMPOSER_RADIUS = 24`, Minimum Touch Target `44.0pt` on iPad.

## 3. Asset & Licensing Clearance (`ASSET-INVENTORY.json`)

- **Upstream Assets Inventoried**: `116` files + `95` `theme::Icon` enum variants.
- **Legacy Existing Assets**: `10` files (AppIcons + 3 tab icons only).
- **GPL-2.0 Rejected Assets (`DISP-11`)**: `assets/sounds/alert.wav, assets/sounds/receive.wav` — Pidgin GPL-2.0 audio MUST NOT enter static iOS binary; replace with native `AudioServicesPlaySystemSound` or CC0/MIT CAF files.
- **English UI Baseline Exclusions**: `17` `.po`/`.pot` translation files excluded under `EXC-0001`.

## 4. Cross-Stack Component Inventory (`COMPONENT-INVENTORY.json`)

| Component ID | Name | Legacy Fidelity | Target iOS Component |
|---|---|---|---|
| `CMP-001` | AppShellAndNavigationRail | `STRUCTURAL_GAP` | ZFLRootSplitViewController + ZFLNavigationRailView (Landscape 52pt vertical rail) / compact bottom switcher (Portrait) |
| `CMP-002` | ChatListPanelAndRows | `DEGRADED` | ZFLChatListViewController + ZFLChatRowCell (68pt height) + ZFLFilterChipBar |
| `CMP-003` | ConversationHeaderAndOverlays | `DEGRADED` | ZFLConversationHeaderView (60pt translucent tint header + avatar + online/last-seen/typing subtitle + search/call/info pills) + ZFLPinnedBannerView (44pt cycling up to 3 pins) + ZFLUnreadDividerView |
| `CMP-004` | StructuredMessageBubbleCell | `CRITICAL_PARITY_FAILURE` | ZFLMessageCell hierarchy with separate UIViews/CALayers: SenderNameHeader (28pt group avatar), ForwardedHeader, QuotedReplyCard (left accent bar), FormattedBodyTextView (CoreText NSAttributedString clickable links/mentions/spoilers), RichAttachmentSlot, FooterStack (Edited label, Timestamp, Graphical Tick UIImageView), AnchoredReactionStrip |
| `CMP-005` | RichBubbleContentCards | `MISSING` | Dedicated bubble body renderers: ZFLMediaAlbumGridView (protocol + loose 2-4+ grid), ZFLInlineVideoPlayerView, ZFLRoundPTVView (220pt circle), ZFLVoiceWaveformView (64-bar seekable + 1x/1.5x/2x speed pill), ZFLDocumentCardView (2-line wrap, page count, bytes), ZFLLinkPreviewCard, ZFLMotionPhotoView, ZFLLocationCard (300pt map preview), ZFLContactCardView (vCard), ZFLPollCardView (interactive options + View Votes), ZFLInteractiveCarouselView (280pt cards), ZFLCallEventBubbleView |
| `CMP-006` | MultilineComposerAndOverlays | `DEGRADED` | ZFLComposerContainerView (COMPOSER_RADIUS=24, auto-growing UITextView 1-6 lines): TopBannerSlot (QuotedReply / EditingBanner / SelectionToolbar / ReadOnlyChannelOrBlockedBanner), InlineStagingStrip (56pt attachment tiles + ViewOnce toggle + Edit/Crop), AutocompletePopover (@mention w/ @all guard, :emoji:), PlusAttachmentMenu (Photo/Video, Document, Camera, Poll, Contact, StickerMaker, Location), VoiceRecordingBar (44pt live waveform, slide/cancel, lock), Send/Mic primary morph button |
| `CMP-007` | UnifiedEmojiGifStickerPickerAndMaker | `MISSING` | ZFLMediaPickerPopoverController (420x400 iPad UIPopoverController / bottom sheet in compact width): 3 segmented tabs (CLDR Searchable Emoji w/ skin tones, GIPHY Searchable Animated Grid, Sticker Shelves [Recents, Favorites, Pack shelves, Search, Import .wastickers/Signal/Photos + Sticker Maker crop/outline preview]) |
| `CMP-008` | FullMediaViewerAndImageEditor | `DEGRADED` | ZFLMediaViewerViewController (56pt header w/ sender+timestamp+share/save/star/forward, UIScrollView pinch/double-tap zoom, prev/next arrows, 78pt bottom filmstrip STRIP w/ 56pt thumbs, View-Once burn-on-close notice, Motion Photo inline play toggle) + ZFLImageEditorViewController (non-destructive crop handles HANDLE=13pt, 90deg rotate, undo/reset) |
| `CMP-009` | InfoSearchAndMessageInfoDrawers | `MISSING` | ZFLChatInfoViewController (Avatar hero, editable Group Subject & Multiline Description w/ saving/locked states, Mute/Disappearing/ChatLock switches, Invite Link copy/reset/revoke, Permissions editor, Participant admin menu, Shared Media/Docs/Links 3-tab pager, Common Groups, Block/Leave/Clear/Delete actions) + ZFLSearchPaneViewController (global/in-chat query, Calendar day filter) + ZFLMessageInfoViewController (Read/Played/Delivered timestamps) |
| `CMP-010` | AuthLockAndSecurityModals | `DEGRADED` | ZFLLoginLinkingViewController (vector UIImage QR from raw matrix w/ dark/light quiet zone, 8-char Phone Linking Code entry/display, Syncing progress gauge & diagnostic banner, Unlink/Start-Over confirmation) + ZFLAppLockScreenViewController (obscured password entry, wrong-password backoff timer, destructive Forgot Password double-confirm) + ZFLChatLockCodeSheet |
| `CMP-011` | VoipCallsTabAndCallStage | `DEGRADED` | ZFLCallsViewController (Frequent 3-slot strip, Call History rows w/ Voice/Video & Missed tint, Create Call Link card, Call Again) + ZFLCallStageViewController (Incoming ring banner w/ Accept Audio / Accept Video / Decline, Active 1:1 & Group up to 12 tiles aspect 3:4..16:9, Draggable PiP PREVIEW_SHARE=0.24, 56pt Control Dock [Mute, Camera, Switch Camera, Speaker/Audio Route Picker, Add/Participants, Hangup], Minimized floating call pill) |
| `CMP-012` | SettingsThemesPrivacyAndExport | `DEGRADED` | ZFLSettingsSplitViewController (640pt readable column + live search `settings-search`, 8 sections: Account & Profile, Chats & Themes/Wallpaper swatches + Custom JSON theme picker, Privacy [7 server categories + Blocked Contacts + Read Receipts], Notifications [Previews, Repeat Throttle 10min, Sound toggle], App Lock, Media/Cache/Storage Quota & Export, Linked Devices & Proxy, Keyboard Shortcuts & Diagnostic Log Export) |
| `CMP-013` | LegacySuperiorPersonalArchiveAndControls | `LEGACY_ONLY_KEEP` | Retain & align visually with Palette tokens: ZFLArchiveBrowserViewController (read-only encrypted snapshot inspection, restore status mode=2, integrity indicator ZFLANC4/ZFLREC4) + ZFLDiagnosticsController (replacing ad-hoc Controls clutter inside Settings > Diagnostics). |

## 5. Complete Visual Screen & Bubble Catalog (`VIS-0001..VIS-0076`)

| VIS ID | Area | Screen / Surface | Legacy Status | iOS Pattern | Primary Tasks | Gate |
|---|---|---|---|---|---|---|
| `VIS-0001` | Auth & Onboarding | Welcome / Unlinked QR Pairing Screen | `MISSING` | `TaskCard+VectorQR` | TASK-0014 | TEST-0007 |
| `VIS-0002` | Auth & Onboarding | Phone Number Pairing Code Entry & 8-Char Display | `DEGRADED` | `Modal/Card` | TASK-0014 | TEST-0007 |
| `VIS-0003` | Auth & Onboarding | Initial History Sync Progress & Reconnect Banner | `DEGRADED` | `Banner+Progress` | TASK-0007, TASK-0014, TASK-0021 | TEST-0010, TEST-0032 |
| `VIS-0004` | Auth & Onboarding | Offline / Sync Error / Retry Connection Banner | `DEGRADED` | `TopBanner` | TASK-0007, TASK-0012 | TEST-0010 |
| `VIS-0005` | Auth & Onboarding | Multi-Account Switcher Popover (280pt) | `MISSING` | `PopoverMenu` | TASK-0008, TASK-0012 | TEST-0012 |
| `VIS-0006` | Auth & Onboarding | Explicit Unlink vs Non-Destructive Start-Over Dialog | `DEGRADED` | `ConfirmSheet` | TASK-0007 | TEST-0011 |
| `VIS-0007` | Security & Lock | App Lock Full-Screen Blur/Solid Guard | `DEGRADED` | `BlockingOverlay` | TASK-0033 | TEST-0049 |
| `VIS-0008` | Security & Lock | App Lock Wrong Password Backoff Countdown | `MISSING` | `InlineErrorState` | TASK-0033 | TEST-0049 |
| `VIS-0009` | Security & Lock | App Lock Destructive Forgot Password Reset Dialog | `MISSING` | `TwoStepConfirm` | TASK-0033 | TEST-0049 |
| `VIS-0010` | Security & Lock | App Lock Setup & Auto-Lock Timeout Picker | `MISSING` | `SettingsModal` | TASK-0033 | TEST-0049 |
| `VIS-0011` | Shell & Navigation | iPad Landscape 3-Pane Split Layout (Rail + Chats + Conversation) | `STRUCTURAL_GAP` | `SplitView` | TASK-0012 | TEST-0017 |
| `VIS-0012` | Shell & Navigation | iPad Portrait Narrow 1-Pane Navigation w/ Back Button | `DEGRADED` | `StackPush` | TASK-0012 | TEST-0017 |
| `VIS-0013` | Shell & Navigation | Navigation Rail Compact Strip (52pt, Badges, Avatars, Settings) | `MISSING` | `VerticalRail` | TASK-0012 | TEST-0017 |
| `VIS-0014` | Shell & Navigation | Locked Chats Folder Entry & Unlock Passcode Sheet | `MISSING` | `LockedSection` | TASK-0033 | TEST-0049 |
| `VIS-0015` | Shell & Navigation | Archived Chats Drawer & Keep-Archived Header | `DEGRADED` | `SubView` | TASK-0017 | TEST-0019 |
| `VIS-0016` | Shell & Navigation | Empty Conversation / Placeholder Selection Canvas | `DEGRADED` | `EmptyState` | TASK-0012 | TEST-0017 |
| `VIS-0017` | Shell & Navigation | Deep-Link Confirm / Invalid wa.me / Invite Sheet | `MISSING` | `ActionSheet` | TASK-0017 | TEST-0021 |
| `VIS-0018` | Shell & Navigation | New Chat & New Contact / Number Lookup Modal | `DEGRADED` | `FormSheet` | TASK-0024 | TEST-0022 |
| `VIS-0019` | Chat List | Chat List Filter Chips (All, Unread, Favorites, Groups, Labels) | `MISSING` | `HorizontalChipBar` | TASK-0017 | TEST-0019 |
| `VIS-0020` | Chat List | Chat List Row (68pt): Avatar, Pin, Mute, Ticks, Draft/Typing Tint, Unread Pill | `DEGRADED` | `CustomCell` | TASK-0017 | TEST-0018 |
| `VIS-0021` | Chat List | Folded Avatar-Only Compact Chat Sidebar (52pt) | `MISSING` | `CompactList` | TASK-0012, TASK-0017 | TEST-0017 |
| `VIS-0022` | Chat List | Chat Context Menu (Pin, Mute, Read/Unread, Archive, Lock, Clear, Delete) | `DEGRADED` | `LongPress/Popover` | TASK-0017 | TEST-0019 |
| `VIS-0023` | Chat List | Labels Management & Assign Chat Labels Dialog (20 Tags) | `MISSING` | `ChecklistSheet` | TASK-0023 | TEST-0019 |
| `VIS-0024` | Chat List | Global Search Results Panel (Chats, Contacts, Messages w/ Highlights) | `DEGRADED` | `SearchResults` | TASK-0022 | TEST-0035 |
| `VIS-0025` | Chat List | Unread-Only / Starred Messages Collection View | `DEGRADED` | `FilteredList` | TASK-0023 | TEST-0036 |
| `VIS-0026` | Conversation | Conversation Header Pill Bar (WhatsApp Solid vs Messages Frosted Tint) | `DEGRADED` | `TopHeader` | TASK-0012, TASK-0013 | TEST-0017 |
| `VIS-0027` | Conversation | Pinned Messages Cycling Banner (44pt, 3-Pin Cap, Unpin) | `MISSING` | `StickyBanner` | TASK-0023 | TEST-0036 |
| `VIS-0028` | Conversation | Floating Date Chip, Unread Divider & Scroll-to-Bottom/@Mention FAB | `MISSING` | `FloatingChips` | TASK-0013, TASK-0018 | TEST-0023 |
| `VIS-0029` | Conversation | Multiline Composer Pill (Radius 24, Plus, Field, Emoji, Mic/Send) | `DEGRADED` | `AdaptiveBar` | TASK-0019 | TEST-0033 |
| `VIS-0030` | Conversation | Composer Quoted Reply / Edit Message Top Strip | `MISSING` | `AttachedBanner` | TASK-0019 | TEST-0028, TEST-0029 |
| `VIS-0031` | Conversation | Inline Attachment Staging Strip (56pt Tiles, View-Once, Edit, Caption) | `MISSING` | `HorizontalTray` | TASK-0027 | TEST-0042 |
| `VIS-0032` | Conversation | Composer Autocomplete Popover (@Mentions w/ @all, :Emoji:) | `MISSING` | `FloatingPopover` | TASK-0019 | TEST-0027 |
| `VIS-0033` | Conversation | Live Voice Recording Waveform & Lock/Cancel Bar (44pt) | `MISSING` | `RecordingBar` | TASK-0028 | TEST-0045 |
| `VIS-0034` | Conversation | Cross-Chat Persistent Voice Playback Bar (Speed + Seek + Jump) | `MISSING` | `GlobalAudioBar` | TASK-0028 | TEST-0045 |
| `VIS-0035` | Conversation | Multi-Message Selection Toolbar (Forward, Star, Delete, Copy, Cancel) | `MISSING` | `SelectionActionBar` | TASK-0020 | TEST-0034 |
| `VIS-0036` | Message Bubbles | Text Bubble (WhatsApp Tail vs Messages Curled Gradient) | `CRITICAL_PARITY_FAILURE` | `BubbleCell` | TASK-0013 | TEST-0023 |
| `VIS-0037` | Message Bubbles | Formatted Markup & Mixed RTL/Bidi Text Layout (*bold*, code, quote, table) | `MISSING` | `AttributedTextView` | TASK-0018 | TEST-0026 |
| `VIS-0038` | Message Bubbles | Group Bubble w/ Sender Name Color & 28pt Avatar | `CRITICAL_PARITY_FAILURE` | `GroupedBubble` | TASK-0013 | TEST-0023 |
| `VIS-0039` | Message Bubbles | Quoted Reply Jump Card Inside Bubble & Flash Highlight | `CRITICAL_PARITY_FAILURE` | `NestedQuoteCard` | TASK-0013, TASK-0018 | TEST-0028 |
| `VIS-0040` | Message Bubbles | Anchored Emoji Reaction Pill Strip + Quick Bar + Reactor Popover | `CRITICAL_PARITY_FAILURE` | `ReactionOverlay` | TASK-0013, TASK-0018 | TEST-0031 |
| `VIS-0041` | Message Bubbles | Photo Bubble & Inline Multi-Photo Album Grid (Protocol & Loose) | `MISSING` | `MediaGridBubble` | TASK-0027 | TEST-0042 |
| `VIS-0042` | Message Bubbles | In-Place Video & Round Video Note (PTV) Bubble w/ Controls | `MISSING` | `InlineVideoBubble` | TASK-0028 | TEST-0043 |
| `VIS-0043` | Message Bubbles | Motion Photo Paired Still+Clip Bubble Badge & Playback | `MISSING` | `MotionPhotoBubble` | TASK-0030 | TEST-0047 |
| `VIS-0044` | Message Bubbles | PTT Voice Bubble (64-Bar Waveform, 1x/1.5x/2x Speed Pill, Mic/Played Tick) | `MISSING` | `VoiceBubble` | TASK-0028 | TEST-0045 |
| `VIS-0045` | Message Bubbles | Document Card (320pt Max, 2-Line Filename Wrap, Pages, Bytes, Progress/Open-In) | `DEGRADED` | `DocCard` | TASK-0026, TASK-0028 | TEST-0044 |
| `VIS-0046` | Message Bubbles | Rich Link Preview Card (Thumbnail, Domain, Title, Subtitle, Clear) | `MISSING` | `LinkCard` | TASK-0030 | TEST-0047 |
| `VIS-0047` | Message Bubbles | Location Card (300pt Static Preview + Coordinate Copy + Live Fallback Marker) | `MISSING` | `LocationCard` | TASK-0030 | TEST-0047 |
| `VIS-0048` | Message Bubbles | Shared Contact & Contact Array Card (vCard Import) | `MISSING` | `ContactCard` | TASK-0030 | TEST-0047 |
| `VIS-0049` | Message Bubbles | Poll Bubble (Empty, Voted Checkmarks, View Votes Sheet) | `MISSING` | `PollCard` | TASK-0030 | TEST-0047 |
| `VIS-0050` | Message Bubbles | Interactive Business Card, Grouped List & Horizontal Carousel | `MISSING` | `InteractiveCards` | TASK-0030 | TEST-0047 |
| `VIS-0051` | Message Bubbles | Sticker Bubble (180pt Still/Animated WebP) & Pack Card | `MISSING` | `StickerBubble` | TASK-0029 | TEST-0046 |
| `VIS-0052` | Message Bubbles | In-Chat Call Event Bubble (Answered/Missed/Declined, Voice/Video, Call Again) | `MISSING` | `CallEventBubble` | TASK-0032 | TEST-0048 |
| `VIS-0053` | Message Bubbles | View-Once Sealed Pill, Deleted Tombstone & System Timer/Admin Notices | `DEGRADED` | `System/Tombstone` | TASK-0013, TASK-0025, TASK-0027 | TEST-0023, TEST-0039 |
| `VIS-0054` | Overlays & Pickers | 3-Tab Media Picker Popover (CLDR Emoji, GIPHY GIFs, Sticker Shelves) | `MISSING` | `SegmentedPopover` | TASK-0029 | TEST-0046 |
| `VIS-0055` | Overlays & Pickers | Full-Window Media Viewer (56pt Header, Pinch Zoom, Arrows, 78pt Filmstrip) | `DEGRADED` | `ModalViewer` | TASK-0027 | TEST-0043 |
| `VIS-0056` | Overlays & Pickers | Image Crop & Rotate Editor Overlay | `MISSING` | `CropModal` | TASK-0027 | TEST-0042 |
| `VIS-0057` | Overlays & Pickers | Sticker View (300pt), Pack Preview & Sticker Maker Flow | `MISSING` | `StickerModals` | TASK-0029 | TEST-0046 |
| `VIS-0058` | Overlays & Pickers | In-Chat Search Drawer w/ Calendar Day Picker Filter | `MISSING` | `SideDrawer` | TASK-0022 | TEST-0035 |
| `VIS-0059` | Overlays & Pickers | Message Info Per-Recipient Receipts Popover/Sheet | `MISSING` | `DetailSheet` | TASK-0018 | TEST-0025 |
| `VIS-0060` | Overlays & Pickers | Create Poll Dialog & Interactive Grouped List Picker Dialog | `MISSING` | `ModalSheet` | TASK-0030 | TEST-0047 |
| `VIS-0061` | Overlays & Pickers | Multi-Recipient Forward Picker w/ Review & Blocked/View-Once Warnings | `MISSING` | `PickerModal` | TASK-0020 | TEST-0030 |
| `VIS-0062` | Groups & Info | Contact / Channel Info Drawer (Profile, Mute, Block, Common Groups, Shared Tabs) | `DEGRADED` | `RightDrawer` | TASK-0025 | TEST-0038 |
| `VIS-0063` | Groups & Info | Group Info Panel (Editable Name/Desc, Saving, Locked State, Admin & Invite Controls) | `MISSING` | `RightDrawer` | TASK-0025 | TEST-0038, TEST-0039 |
| `VIS-0064` | Groups & Info | 2-Step New Group Creator (Participant Search -> Group Identity) | `MISSING` | `TwoStepModal` | TASK-0025 | TEST-0038 |
| `VIS-0065` | VoIP Calls | Calls History Tab (Frequent 3-Card Row, Filters, Call Links, Call Again) | `MISSING` | `MasterList` | TASK-0032 | TEST-0048 |
| `VIS-0066` | VoIP Calls | Incoming / Outgoing / Active 1:1 Voice & Video Call Surface (PiP + 56pt Dock) | `DEGRADED` | `FullCallStage` | TASK-0031, TASK-0032 | TEST-0048 |
| `VIS-0067` | VoIP Calls | Group Call Multi-Tile Grid (Up to 12 Tiles), Add Participants & Minimized Call Pill | `MISSING` | `GroupCallGrid` | TASK-0032 | TEST-0048 |
| `VIS-0068` | VoIP Calls | Audio Route / Device Picker Sheet (Receiver, Speaker, Bluetooth) | `MISSING` | `ActionSheet` | TASK-0031, TASK-0032 | TEST-0048 |
| `VIS-0069` | Settings & Privacy | Searchable 8-Section Settings View (640pt Readable Column) | `DEGRADED` | `SplitSettings` | TASK-0035 | TEST-0050 |
| `VIS-0070` | Settings & Privacy | Theme Swatches, Custom JSON Theme Import & Wallpaper Selector | `MISSING` | `ThemeGallery` | TASK-0011, TASK-0035 | TEST-0050 |
| `VIS-0071` | Settings & Privacy | 7 Server Privacy Categories & Blocked Contacts Manager | `MISSING` | `PrivacyDetail` | TASK-0033 | TEST-0049 |
| `VIS-0072` | Settings & Privacy | Account Profile Editor (Photo, Display Name, About) & Linked Devices List | `DEGRADED` | `ProfileForm` | TASK-0035 | TEST-0050 |
| `VIS-0073` | Settings & Privacy | Streaming Chat Export Progress Modal & Redacted Diagnostic Log Export | `DEGRADED` | `ProgressModal` | TASK-0036, TASK-0041 | TEST-0051, TEST-0054 |
| `VIS-0074` | Settings & Privacy | Keyboard Shortcuts Cheat-Sheet Modal (iPad Hardware Keyboard + Touch Tips) | `MISSING` | `TwoColumnSheet` | TASK-0037 | TEST-0053 |
| `VIS-0075` | Legacy Exclusive | Keychain Encrypted Archive Inspector & Recovery Banner (ZFLANC4 / ZFLREC4) | `LEGACY_ONLY_KEEP` | `ArchiveBrowser` | TASK-0009 | TEST-0013, TEST-0015 |
| `VIS-0076` | Accessibility | VoiceOver Labels, Redacted Lock Speech & Focus Return Highlights | `DEGRADED` | `UIAccessibilityTree` | TASK-0037 | TEST-0053 |

## 6. iPad Touch & Hardware Keyboard Interaction Matrix (`UX-0001..UX-0064`)

| UX ID | Area | Desktop Interaction | iPad Touch & Hardware Keyboard Adaptation | REQ | TEST |
|---|---|---|---|---|---|
| `UX-0001` | Shell | Hover/Click Navigation Rail Tab | Tap Rail/Tab Icon + Cmd+1/2/3 Hardware Keys | `REQ-0022` | `TEST-0017` |
| `UX-0002` | Shell | Toggle Sidebar Collapse / Avatar-Only Compact Width | Split-View Drag / Toggle Button + Cmd+B | `REQ-0022` | `TEST-0017` |
| `UX-0003` | Shell | Back / Forward Chat History Mouse Buttons & Alt+Left/Right | Swipe Back Edge + Header History Arrows + Cmd+[/] | `REQ-0025` | `TEST-0020` |
| `UX-0004` | Shell | Switch Active Linked Account via Rail Avatar Menu | Tap Account Avatar -> Popover Switch (Isolated DB/Cache) | `REQ-0014` | `TEST-0012` |
| `UX-0005` | Auth | Scan QR Code or Enter 8-Char Phone Pairing Code | Full-Width Crisp Vector QR + Auto-Advancing PIN Field | `REQ-0008` | `TEST-0007` |
| `UX-0006` | Auth | Recover Pre-Ready 515 Stream Restart Silently | Non-Blocking Spinner w/ State Preservation | `REQ-0009` | `TEST-0007` |
| `UX-0007` | Auth | Explicit Unlink vs Non-Destructive Start-Over Action | Two-Option Destructive Sheet Preserving History Option | `REQ-0013` | `TEST-0011` |
| `UX-0008` | Chat List | Click Filter Chip (All, Unread, Favorites, Groups, Labels) | Tap Horizontal Filter Chip (Mutually Exclusive w/ Archive/Locked) | `REQ-0024` | `TEST-0019` |
| `UX-0009` | Chat List | Right-Click Chat Row Context Menu | Long-Press Context Sheet & Swipe-Left Actions (Mute/Pin/Archive) | `REQ-0023` | `TEST-0019` |
| `UX-0010` | Chat List | Keyboard Arrow Up/Down Selection + Enter to Open | Hardware Up/Down Arrow Support + Direct Tap | `REQ-0089` | `TEST-0053` |
| `UX-0011` | Chat List | Unlock Locked Chats Folder w/ Passcode | Passcode Prompt -> Isolated Unlocked Session Window | `REQ-0080` | `TEST-0049` |
| `UX-0012` | Chat List | Assign / Manage up to 20 Color Labels on Chat | Popover Checklist in Chat Actions / Settings | `REQ-0024` | `TEST-0019` |
| `UX-0013` | Search | In-Chat Search + Up/Down Match Stepping + Calendar Day Filter | Search Header Strip + Prev/Next Buttons + Date Picker Sheet | `REQ-0044` | `TEST-0035` |
| `UX-0014` | Search | Deep Link wa.me / whatsapp:// / Invite Link Handling | UIApplication openURL -> Safe Parse -> Confirm/Prefill Keeping Draft | `REQ-0026` | `TEST-0021` |
| `UX-0015` | Search | New Chat / Lookup Unknown Phone via libphonenumber | Modal Sheet w/ Live Country Formatting & Existence Check | `REQ-0027` | `TEST-0022` |
| `UX-0016` | Conversation | Per-Chat Scroll Position Save & Instant Jump-to-Bottom FAB | UITableView ContentOffset Anchor Map + Floating Down Pill | `REQ-0047` | `TEST-0020` |
| `UX-0017` | Conversation | Swipe / Double-Click / Menu Reply-to-Message | Swipe Right Bubble Gesture + Long-Press Reply Action | `REQ-0035` | `TEST-0028` |
| `UX-0018` | Conversation | Click Quoted Preview -> Scroll to Original & Briefly Flash Row | Tap Quoted Card -> Smooth Scroll + Pulse Accent Background Highlight | `REQ-0035` | `TEST-0028` |
| `UX-0019` | Conversation | Private Reply to Group Message -> Opens 1:1 w/ Source Quote | Long-Press Group Bubble -> Reply Privately -> 1:1 Composer Banner | `REQ-0035` | `TEST-0028` |
| `UX-0020` | Conversation | Tap Reaction Pill (Toggle Own Vote) or Hover '+' Quick React | Tap Pill Toggles Own Reaction; Tap/Long-Press Opens 6-Emoji Bar + All | `REQ-0039` | `TEST-0031` |
| `UX-0021` | Conversation | Inspect Reaction Reactor List Popover | Tap Existing Pill Cluster or Long-Press -> Reactor Breakdown Sheet | `REQ-0039` | `TEST-0031` |
| `UX-0022` | Conversation | Edit Sent Message Within Window (Restore Original on Failure) | Long-Press Own Bubble -> Edit -> Composer Mode -> Failure Restores Body | `REQ-0036` | `TEST-0029` |
| `UX-0023` | Conversation | Delete for Me vs Revoke for Everyone Confirmation | Eligible Window Check -> Two-Action Confirmation Sheet | `REQ-0037` | `TEST-0029` |
| `UX-0024` | Conversation | Ctrl-Click / Shift-Click Multi-Message Select + 400-Row Auto-Scroll | Select Action Bar + Tap-to-Check Rows + Range Select + Select-All | `REQ-0043` | `TEST-0034` |
| `UX-0025` | Conversation | Copy Formatted Multi-Message WhatsApp Transcript | Clipboard Formatted [DD/MM, HH:MM] Sender: Body | `REQ-0043` | `TEST-0034` |
| `UX-0026` | Conversation | Forward Selected Messages w/ 5-Recipient Cap & View-Once Filter | Forward Picker Excluding View-Once & Enforcing Limits | `REQ-0038` | `TEST-0030` |
| `UX-0027` | Conversation | Cycle Up to 3 Pinned Messages Banner & Jump/Unpin | Tap Banner Cycles Through Pinned IDs & Scrolls Conversation | `REQ-0046` | `TEST-0036` |
| `UX-0028` | Conversation | Open Message Info Per-Recipient Receipts | Long-Press -> Info -> Delivered/Read/Played Timestamps Sheet | `REQ-0031` | `TEST-0025` |
| `UX-0029` | Composer | Multiline Auto-Grow + Enter-to-Send Toggle vs Hardware Shift+Enter | UITextView Growth (1-6 Lines) + Setting Toggle + Hardware UIKeyCommand | `REQ-0033` | `TEST-0026` |
| `UX-0030` | Composer | Type '@' Inline Group Mention Completion (Accent-Insensitive + @all) | Live Floating Popover Filtering Participants + Admin-Only @all | `REQ-0034` | `TEST-0027` |
| `UX-0031` | Composer | Type ':' Inline Emoji Shortcode Autocomplete | Live Floating CLDR Grid Above Composer | `REQ-0033` | `TEST-0026` |
| `UX-0032` | Composer | Paste Image/Text + Clipboard Stage Preview + Undo/Redo (Ctrl+Z) | iOS Paste Intercept Staging Images Safely + Durable Per-Chat Draft Undo | `REQ-0042` | `TEST-0033` |
| `UX-0033` | Composer | Plus '+' Menu Attachment Actions (Photo, File, Poll, Contact, Sticker) | UIPopoverPresentationController Action Grid Above Composer | `REQ-0057` | `TEST-0042` |
| `UX-0034` | Composer | Hold / Tap Mic to Record PTT Voice Note (300s Cap, Cancel, Lock) | Press-Hold or Tap Mic -> Live 64-Bar Meter + Swipe/Tap Cancel or Send | `REQ-0063` | `TEST-0045` |
| `UX-0035` | Composer | Toggle View-Once Photo Staging & Warning Before Send | Tap (1) Pill on Staged Image Tile -> Sealed Envelope Preview | `REQ-0057` | `TEST-0042` |
| `UX-0036` | Media | Tap Photo/Album Tile -> Open Full-Window Viewer w/ Filmstrip | Animated Push/Fade Modal w/ Pinch Zoom & Bottom Filmstrip | `REQ-0058` | `TEST-0043` |
| `UX-0037` | Media | Edit / Crop / Rotate Staged Image Non-Destructively Before Send | Tap Pencil on Staging Tile -> 13pt Crop Handles + 90deg Rotate | `REQ-0057` | `TEST-0042` |
| `UX-0038` | Media | Tap In-Place Video / Round PTV Bubble -> Toggle Play & Expand | Tap Bubble Plays Inline Muted/Unmuted; Fullscreen Expands to Viewer | `REQ-0059` | `TEST-0043` |
| `UX-0039` | Media | Tap Motion Photo Badge -> Play Paired Video Clip Inline or Viewer | Tap Motion Badge Overlay Plays Clip Smoothly Over Still | `REQ-0070` | `TEST-0047` |
| `UX-0040` | Media | Tap Voice Message Play/Seek Bar & Cycle 1x -> 1.5x -> 2x Speed | Scrub Waveform Directly + Tap Speed Pill + Global Cross-Chat Bar | `REQ-0064` | `TEST-0045` |
| `UX-0041` | Media | Cancel In-Flight Streaming Media Upload/Download Cleanly | Tap 'X' Overlay Inside Progress Ring -> Aborts Transfer & Cleans Partial File | `REQ-0054` | `TEST-0040` |
| `UX-0042` | Media | Tap Document Card -> Download if Needed -> UIDocumentInteractionController | Progress Ring -> Open-In Sheet Retaining Original Filename | `REQ-0060` | `TEST-0044` |
| `UX-0043` | Pickers | Switch Picker Tabs (Emoji, GIFs, Stickers) & Search Dynamically | Popover Segmented Control w/ Debounced GIPHY & CLDR Queries | `REQ-0065` | `TEST-0046` |
| `UX-0044` | Pickers | Long-Press Sticker -> Add/Remove Favorite & Remove Recent | Long-Press Sticker Tile -> Star/Unstar (Synced) or Remove from Recents | `REQ-0066` | `TEST-0046` |
| `UX-0045` | Pickers | Import .wastickers / Signal Zip / Image into Custom Sticker Maker | UIDocumentPicker -> Validate & Crop Square Sticker Pack Locally | `REQ-0067` | `TEST-0046` |
| `UX-0046` | Rich Content | Submit Poll Vote, Toggle Selection, Open Voters Results Sheet | Tap Option Checkboxes (Single/Multi Cap) + Tap View Votes | `REQ-0073` | `TEST-0047` |
| `UX-0047` | Rich Content | Tap Interactive Card Quick Reply, List Picker Dialog or Copy Code | Opens Grouped Modal Picker / Sends Interactive Reply / Copies to Pasteboard | `REQ-0074` | `TEST-0047` |
| `UX-0048` | Rich Content | Copy Coordinates or Open Static Location Card Safely | Copies Lat/Lon or Opens Apple Maps URL Prompted Safely | `REQ-0071` | `TEST-0047` |
| `UX-0049` | Rich Content | Import vCard from Shared Contact Card | Tap Save Contact -> CNContactViewController / ABNewPersonViewController | `REQ-0072` | `TEST-0047` |
| `UX-0050` | Groups/Info | Create 2-Step New Group (Pick Members -> Set Photo & Subject) | Next Button Enables at >=1 Contact -> Async Group Creation Progress | `REQ-0051` | `TEST-0038` |
| `UX-0051` | Groups/Info | Edit Group Subject/Description Inline & Copy/Reset Invite Link | Pencil Toggle + Checkmark Commit (Shows Saving State & Rollback on Err) | `REQ-0051` | `TEST-0038` |
| `UX-0052` | Groups/Info | Change Group Permissions & Disappearing Timer w/ Server ACK | Toggle Switches Commit to Server & Update In-Chat System Notice | `REQ-0052` | `TEST-0039` |
| `UX-0053` | VoIP Calls | Accept Audio, Accept Video, Decline or Hangup Active Call | Prominent 56pt Buttons w/ Atomic State-Machine Guard | `REQ-0075` | `TEST-0048` |
| `UX-0054` | VoIP Calls | Switch Front/Back Camera Safely w/ Failure Rollback | Single In-Flight Toggle Lock; Reverts Camera Preview if Capture Fails | `REQ-0076` | `TEST-0048` |
| `UX-0055` | VoIP Calls | Drag Local PiP Preview & Minimize Call to Top Bar Pill | UIPanGestureRecognizer Corner Snap + Minimize Button Preserving Audio/Video | `REQ-0077` | `TEST-0048` |
| `UX-0056` | VoIP Calls | Switch Audio Output Route (Receiver / Speakerphone / Bluetooth) | MPVolumeView / AVAudioSession Route Sheet Avoiding Stale Reactivation | `REQ-0075` | `TEST-0048` |
| `UX-0057` | Settings | Search Across 8 Settings Sections Instantly | UISearchBar Filtering Section Rows Live by Keyword & Synonymous Terms | `REQ-0083` | `TEST-0050` |
| `UX-0058` | Settings | Select Built-In Theme or Import Custom JSON Palette | Live Theme Switch Updating Whole Split-View Hierarchy Immediately | `REQ-0084` | `TEST-0050` |
| `UX-0059` | Settings | Modify Any of 7 Server Privacy Categories w/ Server Readback | Picker Row -> Immediate Server IQ Write & Revert Toast on Error | `REQ-0079` | `TEST-0049` |
| `UX-0060` | Settings | Streaming Cancelable Chat Export (UTF-8 Text + Optional Media ZIP) | Progress Modal w/ Live Count & Cancel Button Cleaning Partial Archive | `REQ-0086` | `TEST-0051` |
| `UX-0061` | Settings | Export Redacted Diagnostic Logs via UIActivityViewController | Strips Phone/JID/Tokens Automatically Before Share Sheet | `REQ-0091` | `TEST-0054` |
| `UX-0062` | Keyboard/A11y | VoiceOver Navigation Through Bubbles, Composer & Calls | Accessible Grouping Labels w/o Concatenation + Lock-Safe Redaction | `REQ-0088` | `TEST-0053` |
| `UX-0063` | Keyboard/A11y | iPad Hardware Keyboard Shortcuts (Cmd+F, Cmd+N, Esc, Ctrl/Alt+2) | UIResponder keyCommands Exposed in Root & Chat Controllers | `REQ-0089` | `TEST-0053` |
| `UX-0064` | Legacy Archive | Inspect Encrypted Keychain Archive & Recover Anchor Error State | Read-Only Unlocked View + Clear Locked Keychain Unlock Prompt | `REQ-0016` | `TEST-0013` |

## 7. Reference Screenshot & Physical Visual Parity Verification (`SCREENSHOT-MANIFEST.json` / `VISUAL-ACCEPTANCE.json`)

- **Desktop Headless Capture Status**: `CAPTURED_COMPLETE` (`18` captured files)
- **Legacy Device/Simulator Capture Status**: `BLOCKED_NO_PHYSICAL_IPAD2_OR_XCODE_HOST` — Target is physical iPad2,4 ARMv7 iOS 9.3.5 (no Xcode/iOS Simulator on Linux VM; physical device parity execution reserved for authorized T26 / TEST-0057 phase per AGENTS.md).
- **Visual Acceptance Criteria Count**: `76` (`SPECIFIED_PENDING_IMPLEMENTATION_AND_PHYSICAL_CAPTURE`)

| Shot ID | Flags | File | Dimensions | SHA-256 |
|---|---|---|---|---|
| `SHOT-01` | `chat` | `spec/reference-screenshots/SHOT-01_chat.png` | `1280x800` | `defdcae42819c1f8...` |
| `SHOT-02` | `chat,light` | `spec/reference-screenshots/SHOT-02_chat_light.png` | `1280x800` | `2e22d9774f24e7cf...` |
| `SHOT-03` | `chat,messages` | `spec/reference-screenshots/SHOT-03_chat_messages.png` | `1280x800` | `9813833a3c33b3d4...` |
| `SHOT-04` | `chat,messages-light` | `spec/reference-screenshots/SHOT-04_chat_messages-light.png` | `1280x800` | `751fb01e9cefdb15...` |
| `SHOT-05` | `login` | `spec/reference-screenshots/SHOT-05_login.png` | `1280x800` | `2f23333b045c5430...` |
| `SHOT-06` | `pair` | `spec/reference-screenshots/SHOT-06_pair.png` | `1280x800` | `55ed04924dda54f1...` |
| `SHOT-07` | `composer-tools,reply` | `spec/reference-screenshots/SHOT-07_composer-tools_reply.png` | `1280x800` | `c0caed80e9201936...` |
| `SHOT-08` | `reactions,quotes,pinned` | `spec/reference-screenshots/SHOT-08_reactions_quotes_pinned.png` | `1280x800` | `e277018df4b319fb...` |
| `SHOT-09` | `poll-voted,location,shared-contact` | `spec/reference-screenshots/SHOT-09_poll-voted_location_shared-contact.png` | `1280x800` | `b5d5da89564c2f00...` |
| `SHOT-10` | `carousel,interactive-actions` | `spec/reference-screenshots/SHOT-10_carousel_interactive-actions.png` | `1280x800` | `13568c1fc0018055...` |
| `SHOT-11` | `voice,video,documents` | `spec/reference-screenshots/SHOT-11_voice_video_documents.png` | `1280x800` | `ef3d82ed3859baf4...` |
| `SHOT-12` | `stickers,gifs` | `spec/reference-screenshots/SHOT-12_stickers_gifs.png` | `1280x800` | `07f462b0515e87eb...` |
| `SHOT-13` | `group-info,message-info` | `spec/reference-screenshots/SHOT-13_group-info_message-info.png` | `1280x800` | `dba9daf60511b342...` |
| `SHOT-14` | `calls,group-call` | `spec/reference-screenshots/SHOT-14_calls_group-call.png` | `1280x800` | `43b195a3ced8360f...` |
| `SHOT-15` | `settings,shortcuts` | `spec/reference-screenshots/SHOT-15_settings_shortcuts.png` | `1280x800` | `c8c22ae3af12ac70...` |
| `SHOT-16` | `app-lock,locked-open` | `spec/reference-screenshots/SHOT-16_app-lock_locked-open.png` | `1280x800` | `fd407a7ea23be4ec...` |
| `SHOT-17` | `preview,crop` | `spec/reference-screenshots/SHOT-17_preview_crop.png` | `1280x800` | `18b12fcdc253e3f2...` |
| `SHOT-18` | `rtl-self,meta-ai` | `spec/reference-screenshots/SHOT-18_rtl-self_meta-ai.png` | `1280x800` | `20f57f49b23b5c6e...` |
