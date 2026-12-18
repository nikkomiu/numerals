import {themes as prismThemes} from 'prism-react-renderer';
import type {Config} from '@docusaurus/types';
import type * as Preset from '@docusaurus/preset-classic';

// Served from its own domain, at the root path.
const config: Config = {
  title: 'Numerals',
  tagline: 'Build chord progressions by scale degree and play them to your DAW as MIDI',
  favicon: 'img/logo.svg',

  future: {
    v4: true,
  },

  url: 'https://numerals.miu.guru',
  baseUrl: '/',
  organizationName: 'nikkomiu',
  projectName: 'numerals',
  trailingSlash: false,

  onBrokenLinks: 'throw',

  i18n: {
    defaultLocale: 'en',
    locales: ['en'],
  },

  markdown: {
    hooks: {
      onBrokenMarkdownLinks: 'throw',
    },
  },

  presets: [
    [
      'classic',
      {
        docs: {
          sidebarPath: './sidebars.ts',
          editUrl: 'https://github.com/nikkomiu/numerals/tree/main/docs/',
        },
        blog: false,
        theme: {
          customCss: './src/css/custom.css',
        },
      } satisfies Preset.Options,
    ],
  ],

  themeConfig: {
    image: 'img/screenshots/overview.png',
    colorMode: {
      defaultMode: 'dark',
      respectPrefersColorScheme: true,
    },
    navbar: {
      title: 'Numerals',
      logo: {
        alt: 'Numerals',
        src: 'img/logo.svg',
      },
      items: [
        {type: 'docSidebar', sidebarId: 'guide', position: 'left', label: 'Guide'},
        {to: '/docs/reference/keyboard', label: 'Shortcuts', position: 'left'},
        {href: 'pathname:///app/', label: 'Web app', position: 'right'},
        {
          href: 'https://github.com/nikkomiu/numerals/releases',
          label: 'Download',
          position: 'right',
        },
        {
          href: 'https://github.com/nikkomiu/numerals',
          label: 'GitHub',
          position: 'right',
        },
      ],
    },
    footer: {
      style: 'dark',
      links: [
        {
          title: 'Docs',
          items: [
            {label: 'Getting started', to: '/docs/'},
            {label: 'Keyboard shortcuts', to: '/docs/reference/keyboard'},
            {label: 'Text format', to: '/docs/reference/text-format'},
          ],
        },
        {
          title: 'Project',
          items: [
            {label: 'GitHub', href: 'https://github.com/nikkomiu/numerals'},
            {label: 'Web app', href: 'pathname:///app/'},
            {label: 'Sponsor', href: 'https://github.com/sponsors/nikkomiu'},
            {label: 'Releases', href: 'https://github.com/nikkomiu/numerals/releases'},
            {label: 'Issues', href: 'https://github.com/nikkomiu/numerals/issues'},
          ],
        },
      ],
      copyright: `Numerals is free software under the GPL-3.0-or-later license.`,
    },
    prism: {
      theme: prismThemes.github,
      darkTheme: prismThemes.dracula,
      additionalLanguages: ['bash', 'json'],
    },
  } satisfies Preset.ThemeConfig,
};

export default config;
