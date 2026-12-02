FROM node:26-slim AS base
WORKDIR /app
COPY package.json pnpm-lock.yaml ./
# node 25+ ships w/o corepack; install pnpm ver from packageManager
RUN npm install -g "$(node -p 'require("./package.json").packageManager')"

FROM base AS build
RUN pnpm install --frozen-lockfile
COPY . .
RUN pnpm build

FROM base AS prod-deps
RUN pnpm install --prod --frozen-lockfile

FROM node:26-slim AS runtime
# tini as pid 1 so SIGTERM stops node
RUN apt-get update && apt-get install -y --no-install-recommends tini \
  && rm -rf /var/lib/apt/lists/*
WORKDIR /app
# 8000 matches compose.prod.yml port mapping
ENV NODE_ENV=production HOST=0.0.0.0 PORT=8000
COPY --from=prod-deps /app/node_modules ./node_modules
COPY --from=build /app/dist ./dist
COPY package.json ./
USER node
EXPOSE 8000
ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["node", "./dist/server/entry.mjs"]
