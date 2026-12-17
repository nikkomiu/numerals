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
      items: ['guide/chords', 'guide/palette', 'guide/inspector', 'guide/melody', 'guide/midi-input'],
    },
    {
      type: 'category',
      label: 'Song and playback',
      collapsed: false,
      items: ['guide/sections', 'guide/outputs', 'guide/daw-setup'],
    },
    {
      type: 'category',
      label: 'Files',
      collapsed: false,
      items: ['guide/files', 'guide/hooktheory'],
    },
    'standalone',
    {
      type: 'category',
      label: 'Reference',
      items: ['reference/keyboard', 'reference/chord-syntax', 'reference/text-format', 'reference/credits'],
    },
  ],
};

export default sidebars;
