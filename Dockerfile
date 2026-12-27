# The server, for a host such as Render or a machine of your own: README.md, "A server for several homes". It expects a
# proxy in front of it that takes care of the encryption, and a disk at /data. The pages are built already.
FROM python:3.13-slim
COPY --from=ghcr.io/astral-sh/uv:0.13.8 /uv /bin/uv
WORKDIR /server
COPY server/pyproject.toml server/uv.lock ./
RUN uv sync --frozen --no-dev --no-install-project --no-cache --compile-bytecode
COPY server/pcbang pcbang
ENV PATH=/server/.venv/bin:$PATH PYTHONUNBUFFERED=1
RUN mkdir /data
VOLUME /data
EXPOSE 8787
CMD ["python", "-m", "pcbang", "--proxy", "--data", "/data/pcbang.db"]
