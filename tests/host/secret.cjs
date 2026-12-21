// Loaded only by a disposable test copy on machines without a system keychain.
const { connect } = require("node:net");
const { join } = require("node:path");
const { once } = require("node:events");
async function exchange(value = "") {
  const socket = connect(join(__dirname, "..", "vault.sock"));
  socket.end(value);
  let previous = "";
  socket.on("data", (chunk) => {
    previous += chunk;
  });
  await once(socket, "close");
  return previous;
}
exports.activate = async (context) => {
  const key = "branchraft.fixture.v1";
  const saved = await exchange();
  if (saved) await context.secrets.store(key, saved);
  context.subscriptions.push(
    context.secrets.onDidChange(async (e) => {
      if (e.key === key) await exchange(await context.secrets.get(key));
    }),
  );
  return require("./dist/host.cjs").activate(context);
};
