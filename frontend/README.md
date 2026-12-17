# YMTV Vue Frontend

Vue 3 + TypeScript + Vite + TailwindCSS frontend for the YMTV site.

## Development

The frontend calls the Rust backend at the same origin. In development, Vite proxies:

- `/api` → `http://127.0.0.1:8080`
- `/media` → `http://127.0.0.1:8080`

```bash
pnpm install
pnpm dev
```

Default development URL: `http://localhost:5174/`

The backend must be running on port `8080` for data, authentication, uploads and CSRF-protected mutations.

## Build

```bash
pnpm build
```

Output: `dist/`

The build contains only static files and is intended to be embedded into the Rust server binary. Vite uses `/` as the asset base.

## Structure

```text
frontend/
├── public/
│   ├── assets/
│   └── favicon.png
├── src/
│   ├── components/
│   ├── composables/
│   ├── layouts/
│   ├── lib/
│   ├── router/
│   ├── stores/
│   ├── views/
│   │   └── admin/
│   ├── App.vue
│   ├── index.css
│   ├── main.ts
│   └── types.ts
├── index.html
├── tailwind.config.js
└── vite.config.ts
```

## Authentication and CSRF

- Session is carried by an HttpOnly cookie.
- `GET /api/bootstrap` returns the current user, public site data and `csrfToken`.
- Every non-GET request except login and register sends `X-CSRF-Token`.
- After every mutation the store re-fetches `/api/bootstrap`.
- The store also refreshes bootstrap every 15 seconds and when the window regains focus.

## Routes

- `/`
- `/about`
- `/share`
- `/share/:noteId`
- `/share/new` — requires login
- `/activities`
- `/activities/:activityId`
- `/profile` — requires login
- `/notifications` — requires login
- `/login`
- `/register`
- `/admin/login`
- `/admin`
- `/admin/members`
- `/admin/activities`
- `/admin/equipment`
- `/admin/storage-cards`
- `/admin/notes`
- `/admin/carousels`
- `/admin/roles`
- Unknown paths render the 404 page.
