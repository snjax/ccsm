import type { Project, SessionMatch } from '../../src/lib/types';

const alphaSessions = [
  {
    id: '11111111-1111-4111-8111-111111111111',
    file_path: '/mock/alpha/2026-05-12T09-00-00.jsonl',
    title: 'Investigate SvelteKit static adapter routing',
    cwd: '/home/snjax/work/alpha',
    started_at: '2026-05-12T09:00:00.000Z',
    updated_at: '2026-05-12T10:42:00.000Z',
    message_count: 38
  },
  {
    id: '22222222-2222-4222-8222-222222222222',
    file_path: '/mock/alpha/2026-05-13T11-20-00.jsonl',
    title: 'Polish sidebar resize persistence',
    cwd: '/home/snjax/work/alpha',
    started_at: '2026-05-13T11:20:00.000Z',
    updated_at: '2026-05-13T12:06:00.000Z',
    message_count: 17
  },
  {
    id: '33333333-3333-4333-8333-333333333333',
    file_path: '/mock/alpha/2026-05-14T08-15-00.jsonl',
    title: 'Review long transcript markdown rendering behavior and overflow handling',
    cwd: '/home/snjax/work/alpha',
    started_at: '2026-05-14T08:15:00.000Z',
    updated_at: '2026-05-14T09:55:00.000Z',
    message_count: 64
  }
];

const betaSessions = [
  {
    id: '44444444-4444-4444-8444-444444444444',
    file_path: '/mock/beta/2026-05-10T15-10-00.jsonl',
    title: 'Parser fixture updates',
    cwd: '/home/snjax/work/beta',
    started_at: '2026-05-10T15:10:00.000Z',
    updated_at: '2026-05-10T16:40:00.000Z',
    message_count: 23
  },
  {
    id: '55555555-5555-4555-8555-555555555555',
    file_path: '/mock/beta/2026-05-11T14-05-00.jsonl',
    title: 'Add terminal resume command guardrails',
    cwd: '/home/snjax/work/beta',
    started_at: '2026-05-11T14:05:00.000Z',
    updated_at: '2026-05-11T15:12:00.000Z',
    message_count: 31
  }
];

const gammaSessions = [
  {
    id: '66666666-6666-4666-8666-666666666666',
    file_path: '/mock/gamma/2026-05-09T18-30-00.jsonl',
    title: 'Plan layout lint coverage',
    cwd: '/home/snjax/work/gamma',
    started_at: '2026-05-09T18:30:00.000Z',
    updated_at: '2026-05-09T19:44:00.000Z',
    message_count: 29
  },
  {
    id: '77777777-7777-4777-8777-777777777777',
    file_path: '/mock/gamma/2026-05-12T13-25-00.jsonl',
    title: 'Search snippets with highlighted content matches',
    cwd: '/home/snjax/work/gamma',
    started_at: '2026-05-12T13:25:00.000Z',
    updated_at: '2026-05-12T13:58:00.000Z',
    message_count: 14
  },
  {
    id: '88888888-8888-4888-8888-888888888888',
    file_path: '/mock/gamma/2026-05-15T07-40-00.jsonl',
    title: 'Tune selected session header density',
    cwd: '/home/snjax/work/gamma',
    started_at: '2026-05-15T07:40:00.000Z',
    updated_at: '2026-05-15T08:33:00.000Z',
    message_count: 42
  },
  {
    id: '99999999-9999-4999-8999-999999999999',
    file_path: '/mock/gamma/2026-05-15T10-00-00.jsonl',
    title: 'Validate markdown tables and code blocks',
    cwd: '/home/snjax/work/gamma',
    started_at: '2026-05-15T10:00:00.000Z',
    updated_at: '2026-05-15T10:48:00.000Z',
    message_count: 53
  }
];

export const populatedMock: { projects: Project[]; markdown: string } = {
  projects: [
    {
      path: '/home/snjax/.claude/projects/alpha',
      encoded_name: 'alpha',
      cwd: '/home/snjax/work/alpha',
      sessions: alphaSessions
    },
    {
      path: '/home/snjax/.claude/projects/beta',
      encoded_name: 'beta',
      cwd: '/home/snjax/work/beta',
      sessions: betaSessions
    },
    {
      path: '/home/snjax/.claude/projects/gamma',
      encoded_name: 'gamma',
      cwd: '/home/snjax/work/gamma',
      sessions: gammaSessions
    }
  ],
  markdown: `# Layout lint session

This transcript exercises paragraphs, lists, tables, blockquotes, code blocks, and details.

## Summary

- Sidebar rows should remain scannable.
- Markdown content should stay centered in the main panel.
- Header controls should not overlap at desktop or tablet sizes.

> A short quoted note remains inside the readable column.

\`\`\`ts
export function layoutState(width: number) {
  return width > 1200 ? 'desktop' : 'compact';
}
\`\`\`

| Area | Expected behavior |
| --- | --- |
| Header | Title, count, search input |
| Sidebar | Project rows and sessions |
| Main | Session header and markdown |

<details>
<summary>Implementation note</summary>

The mock transcript includes enough structure for layout assertions.

</details>
`
};

export const emptyMock: { projects: Project[]; markdown: string } = {
  projects: [],
  markdown: '# Empty session\n\nNo content.'
};

export const searchResultsMock: { projects: Project[]; searchResults: SessionMatch[]; markdown: string } = {
  projects: [
    {
      path: '/home/snjax/.claude/projects/search',
      encoded_name: 'search',
      cwd: '/home/snjax/work/search',
      sessions: [
        {
          id: 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
          file_path: '/mock/search/2026-05-14T10-00-00.jsonl',
          title: 'Find layout overflow in transcript content',
          cwd: '/home/snjax/work/search',
          started_at: '2026-05-14T10:00:00.000Z',
          updated_at: '2026-05-14T10:44:00.000Z',
          message_count: 21
        },
        {
          id: 'bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb',
          file_path: '/mock/search/2026-05-15T12-00-00.jsonl',
          title: 'Refine markdown overflow regression notes',
          cwd: '/home/snjax/work/search',
          started_at: '2026-05-15T12:00:00.000Z',
          updated_at: '2026-05-15T12:38:00.000Z',
          message_count: 27
        }
      ]
    }
  ],
  searchResults: [],
  markdown: populatedMock.markdown
};

searchResultsMock.searchResults = searchResultsMock.projects[0].sessions.map((session) => ({
  session,
  project_path: searchResultsMock.projects[0].path,
  project_encoded_name: searchResultsMock.projects[0].encoded_name,
  matched_field: 'content',
  snippet: `The overflow check found a content match for ${session.title.toLowerCase()}.`
}));
