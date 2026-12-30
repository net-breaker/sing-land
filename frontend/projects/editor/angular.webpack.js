const MonacoWebpackPlugin = require("monaco-editor-webpack-plugin");
const path = require("path");

const MONACO_ROOT = path.resolve(__dirname, "../../../node_modules/monaco-editor");
const MONACO_DIR = path.join(MONACO_ROOT, "esm");

module.exports = {
  module: {
    rules: [
      {
        test: /\.css$/,
        include: MONACO_DIR,
        use: ["css-loader"]
      }
    ]
  },
  plugins: [
    new MonacoWebpackPlugin({
      languages: ["json"],
      monacoEditorPath: MONACO_ROOT
    })
  ]
};
