// Routune tasarım dili 1.0 — Tailwind ön ayarı
// Kullanım (Tailwind 3): tailwind.config.js içinde  presets: [require('./design/tokens/tailwind.preset.js')]
// Tailwind 4 kullanıyorsan: tokens.css'i içe aktar ve bu değerleri @theme bloğuna taşı.
// Renkler tokens.css'teki CSS değişkenlerine bağlıdır; böylece Gündüz/Akşam geçişi otomatik çalışır.

const v = (name) => `var(--${name})`;

module.exports = {
  theme: {
    extend: {
      fontFamily: {
        display: ['"Bricolage Grotesque"', 'system-ui', 'sans-serif'],
        sans: ['Figtree', 'system-ui', '-apple-system', 'sans-serif'],
        editor: ['Newsreader', 'Georgia', 'serif'],
      },
      fontSize: {
        display: ['40px', { lineHeight: '46px', letterSpacing: '-0.02em', fontWeight: '600' }],
        page: ['32px', { lineHeight: '38px', letterSpacing: '-0.02em', fontWeight: '600' }],
        section: ['20px', { lineHeight: '28px', letterSpacing: '-0.01em', fontWeight: '600' }],
        item: ['16px', { lineHeight: '24px', fontWeight: '600' }],
        body: ['15px', { lineHeight: '24px' }],
        small: ['14px', { lineHeight: '20px' }],
        meta: ['13px', { lineHeight: '20px' }],
        label: ['12px', { lineHeight: '16px', letterSpacing: '0.06em', fontWeight: '600' }],
      },
      colors: {
        bg: v('bg'),
        surface: { DEFAULT: v('surface'), 2: v('surface-2'), sunken: v('surface-sunken'), hover: v('surface-hover') },
        segmented: v('segmented-bg'),
        border: { DEFAULT: v('border'), strong: v('border-strong'), hover: v('border-hover') },
        divider: v('divider'),
        ink: { DEFAULT: v('ink'), 2: v('ink-2'), muted: v('ink-muted'), subtle: v('ink-subtle'), disabled: v('ink-disabled') },
        primary: {
          DEFAULT: v('primary'), hover: v('primary-hover'), active: v('primary-active'), on: v('on-primary'),
          soft: v('primary-soft'), 'soft-hover': v('primary-soft-hover'), 'soft-active': v('primary-soft-active'),
          ink: v('primary-ink'), 'ink-strong': v('primary-ink-strong'),
        },
        amber: { DEFAULT: v('amber'), soft: v('amber-soft'), ink: v('amber-ink'), icon: v('amber-icon') },
        danger: { DEFAULT: v('danger'), soft: v('danger-soft'), 'soft-active': v('danger-soft-active'), ink: v('danger-ink') },
        gorev: { DEFAULT: v('type-gorev'), soft: v('type-gorev-soft') },
        rutin: { DEFAULT: v('type-rutin'), soft: v('type-rutin-soft') },
        hedef: { DEFAULT: v('type-hedef'), soft: v('type-hedef-soft') },
        not: { DEFAULT: v('type-not'), soft: v('type-not-soft') },
      },
      borderRadius: {
        xs: '8px', sm: '10px', md: '12px', 'card-sm': '14px', lg: '16px', xl: '20px',
      },
      boxShadow: {
        card: v('shadow-card'),
        'card-hover': v('shadow-card-hover'),
        'nav-active': v('shadow-active-nav'),
        popover: v('shadow-popover'),
        modal: v('shadow-modal'),
        drawer: v('shadow-drawer'),
        focus: v('focus-ring'),
        'input-focus': v('input-focus-ring'),
      },
      height: { control: '44px', 'control-dense': '40px', topbar: '72px' },
      width: { sidebar: '248px' },
      maxWidth: { content: '1200px' },
      transitionTimingFunction: { out: 'cubic-bezier(.2,.8,.2,1)' },
      transitionDuration: { fast: '150ms', base: '200ms', page: '240ms' },
    },
  },
};
