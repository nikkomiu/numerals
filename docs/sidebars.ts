import type {SidebarsConfig} from '@docusaurus/plugin-content-docs';

const sidebars: SidebarsConfig = {
  guide: [
    'index',
    'install',
    'tour',
    {
      type: 'category',
      label: 'Writing',
      collapsed: false,
      items: ['guide/chords', 'guide/palette', 'guide/inspector', 'guide/melody', 'guide/keys', 'guide/midi-input'],
    },
    {
      type: 'category',
      label: 'Song and playback',
      collapsed: false,
      items: ['guide/sections', 'guide/outputs', 'guide/sounds', 'guide/daw-setup'],
    },
    {
      type: 'category',
      label: 'Files',
      collapsed: false,
      items: ['guide/files', 'guide/printing', 'guide/hooktheory'],
    },
    'standalone',
    'guide/themes',
    'privacy',
    {
      type: 'category',
      label: 'Reference',
      items: ['reference/keyboard', 'reference/chord-syntax', 'reference/text-format', 'reference/credits'],
    },
  ],
};

export default sidebars;
