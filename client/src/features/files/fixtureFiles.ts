export function fixtureFiles() {
  const sampleFiles: Record<string, string> = {
    'server.js': `import { createServer } from 'node:http';
import { hostname } from 'node:os';

const port = Number(process.env.PORT || 8080);
const startedAt = Date.now();

// The reverse proxy checks this route every 30 seconds.
function health() {
  return {
    status: 'ok',
    host: hostname(),
    uptime: Math.floor((Date.now() - startedAt) / 1000),
  };
}

const server = createServer((request, response) => {
  const ready = request.url === '/health';
  const body = ready ? health() : { error: 'Not found' };

  response.writeHead(ready ? 200 : 404, {
    'Content-Type': 'application/json',
    'Cache-Control': 'no-store',
  });
  response.end(JSON.stringify(body));
});

server.listen(port, '127.0.0.1', () => {
  console.log('Listening on port', port);
});
`,
    'package.json': JSON.stringify(
      {
        name: 'mistport-web',
        private: true,
        version: '1.4.0',
        type: 'module',
        scripts: { start: 'node server.js', build: 'vite build', dev: 'vite' },
        dependencies: { vue: '^3.5.0' },
        devDependencies: { typescript: '^5.7.0', vite: '^6.0.0' },
      },
      null,
      2,
    ),
    '.env':
      '# Application settings\nNODE_ENV=production\nPORT=8080\nLOG_LEVEL=info\nAPP_NAME=mistport-web\nHEALTH_PATH=/health\n',
    'tsconfig.json': JSON.stringify(
      {
        compilerOptions: {
          target: 'ES2022',
          module: 'ESNext',
          strict: true,
          moduleResolution: 'Bundler',
          skipLibCheck: true,
        },
        include: ['src/**/*.ts', 'src/**/*.vue'],
      },
      null,
      2,
    ),
    'README.md':
      '# Mistport Web\n\n## Local setup\n\nInstall the dependencies and start the development server.\n\n```sh\nyarn install\nyarn dev\n```\n\n## Health check\n\nGET /health returns the current service status.\n',
    'yarn.lock':
      '# yarn lockfile v1\n\nvue@^3.5.0:\n  version "3.5.15"\n\nvite@^6.0.0:\n  version "6.3.0"\n',
    'dist/index.html':
      '<!doctype html>\n<html lang="zh-CN">\n  <head>\n    <meta charset="utf-8">\n    <title>Mistport Web</title>\n  </head>\n  <body>\n    <main id="app">服务运行中</main>\n  </body>\n</html>\n',
    'logs/app.log':
      '10:22:01 INFO  Service started on port 8080\n10:22:04 INFO  GET /health 200 3ms\n10:22:07 WARN  Retrying request 8e4f2a\n10:22:10 INFO  GET /health 200 2ms\n',
    'logs/error.log':
      '10:22:05 ERROR upstream timeout after 3000ms\n10:22:07 WARN  retrying request id=8e4f2a\n10:22:07 ERROR upstream timeout after 3000ms\n',
    'node_modules/.package-lock.json':
      '{\n  "name": "mistport-web",\n  "lockfileVersion": 3,\n  "requires": true\n}\n',
    'src/main.ts':
      "import { createApp } from 'vue';\nimport App from './App.vue';\n\nconst app = createApp(App);\napp.mount('#app');\n",
    'src/App.vue': `<script setup lang="ts">
import { ref } from 'vue';

const title = ref('Mistport Web');
</script>

<template>
  <main class="page">
    <h1>{{ title }}</h1>
    <p>服务运行中</p>
  </main>
</template>

<style scoped>
.page { padding: 24px; }
</style>
`,
    'etc/nginx/nginx.conf':
      'user nginx;\nworker_processes auto;\n\nevents {\n    worker_connections 1024;\n}\n\nhttp {\n    include /etc/nginx/mime.types;\n    sendfile on;\n    keepalive_timeout 65;\n    include /etc/nginx/conf.d/*.conf;\n}\n',
    'etc/nginx/conf.d/default.conf':
      'server {\n    listen 80;\n    server_name web.example;\n\n    location / {\n        proxy_pass http://127.0.0.1:8080;\n        proxy_set_header Host $host;\n        proxy_read_timeout 30s;\n    }\n}\n',
  }

  const files = new Map<string, string | null>()
  for (const path of [
    '/',
    '/var',
    '/var/www',
    '/var/www/app',
    '/var/www/app/dist',
    '/var/www/app/logs',
    '/var/www/app/node_modules',
    '/var/www/app/src',
    '/etc',
    '/etc/nginx',
  ])
    files.set(path, null)
  const order = [
    '.env',
    'package.json',
    'server.js',
    'README.md',
    'tsconfig.json',
    'yarn.lock',
    'dist/index.html',
    'logs/app.log',
    'logs/error.log',
    'node_modules/.package-lock.json',
    'src/main.ts',
    'src/App.vue',
    'etc/nginx/nginx.conf',
    'etc/nginx/conf.d/default.conf',
  ]
  for (const name of order) {
    const contents = sampleFiles[name]
    if (contents === undefined) throw new Error('缺少模拟文件 ' + name)
    if (name.startsWith('etc/nginx/conf.d/')) files.set('/etc/nginx/conf.d', null)
    files.set(name.startsWith('etc/') ? '/' + name : '/var/www/app/' + name, contents)
  }
  return files
}
