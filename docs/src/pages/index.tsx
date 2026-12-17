import type {ReactNode} from 'react';
import clsx from 'clsx';
import Link from '@docusaurus/Link';
import useBaseUrl from '@docusaurus/useBaseUrl';
import Layout from '@theme/Layout';
import Heading from '@theme/Heading';

import styles from './index.module.css';

const DEGREES = [
  ['I', '#dc3545'],
  ['ii', '#fd7e14'],
  ['iii', '#ffc107'],
  ['IV', '#198754'],
  ['V', '#0d6efd'],
  ['vi', '#6610f2'],
  ['vii°', '#d63384'],
];

const FEATURES: {title: string; body: string; to: string}[] = [
  {
    title: 'Keyboard first',
    body: 'Press 1 to 7 to write a chord on that scale degree. Lengths, inversions, sizes and borrowed chords are one key away.',
    to: '/docs/guide/chords',
  },
  {
    title: 'A palette that stays put',
    body: 'Diatonic chords on one row, then borrowed chords, secondary dominants and sevenths, always in the same place for the key you are in.',
    to: '/docs/guide/palette',
  },
  {
    title: 'Melody on top',
    body: 'Draw, type or record a melody by degree above the chords. It plays on its own MIDI channel.',
    to: '/docs/guide/melody',
  },
  {
    title: 'Play it in, see the numeral',
    body: 'Play a chord on your MIDI keyboard and Numerals names it in the key, ready to insert.',
    to: '/docs/guide/midi-input',
  },
  {
    title: 'MIDI out, three lanes',
    body: 'Chords, bass and melody each go out on their own channel, following your DAW’s transport.',
    to: '/docs/guide/outputs',
  },
  {
    title: 'Plugin or app',
    body: 'A CLAP plugin for your DAW and a standalone app with its own audio and MIDI settings. Import and export MIDI, text and song files.',
    to: '/docs/standalone',
  },
];

export default function Home(): ReactNode {
  const shot = useBaseUrl('/img/screenshots/overview.png');
  return (
    <Layout description="Numerals is a free, open-source chord progression plugin and app: write by scale degree, hear it, and send it to your DAW as MIDI.">
      <header className={clsx('hero', 'hero--numerals', styles.hero)}>
        <div className="container">
          <Heading as="h1" className="hero__title">
            Numerals
          </Heading>
          <p className="hero__subtitle">
            Write chord progressions by scale degree. Hear them, add a melody, and play them to
            any track in your DAW.
          </p>
          <div className="degree-row" style={{justifyContent: 'center'}}>
            {DEGREES.map(([n, c]) => (
              <span key={n} className="degree-chip" style={{background: c, color: n === 'iii' ? '#2b2200' : '#fff'}}>
                {n}
              </span>
            ))}
          </div>
          <div className={styles.buttons}>
            <Link className="button button--secondary button--lg" to="/docs/">
              Get started
            </Link>
            <Link
              className="button button--outline button--lg"
              style={{color: '#fff', borderColor: '#fff'}}
              href="https://github.com/nikkomiu/numerals/releases">
              Download
            </Link>
          </div>
          <img src={shot} alt="The Numerals editor" className={clsx('screenshot', styles.shot)} />
        </div>
      </header>
      <main className="container margin-vert--xl">
        <div className="row">
          {FEATURES.map((f) => (
            <div key={f.title} className="col col--4 margin-bottom--lg">
              <Heading as="h3">
                <Link to={f.to}>{f.title}</Link>
              </Heading>
              <p>{f.body}</p>
            </div>
          ))}
        </div>
      </main>
    </Layout>
  );
}
