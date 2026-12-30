const MonacoWebpackPlugin = require("monaco-editor-webpack-plugin");
const path = require("path");

const MONACO_DIR = path.resolve(__dirname, "../../node_modules/monaco-editor/esm");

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
  plugins: [new MonacoWebpackPlugin({ languages: ["json"] })]
};
