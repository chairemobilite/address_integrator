const path = require('path');
const HtmlWebpackPlugin = require('html-webpack-plugin');
const CopyWebpackPlugin = require('copy-webpack-plugin');
const { DefinePlugin, NormalModuleReplacementPlugin } = require('webpack');
/*
The dist directory is where tsc puts the compiled ts files. 
Webpack must use this source directory and output the bundle 
and html file into the www directory.
ts files must import files from other workspaces using WORKSPACE/src/... instead of WORKSPACE/dist/...
NormalModuleReplacementPlugin will replace src by dist in this config (see below)
*/

module.exports = {
    entry: ['./dist/index.js', './src/styles.css'],
    output: {
        path: path.resolve(__dirname, 'www'),
        filename: 'bundle.[contenthash].js',
        clean: true
    },
    resolve: {
        extensions: ['.js']
    },
    module: {
        rules: [
            {
                test: /\.css$/,
                use: ['style-loader', 'css-loader']
            },
            {
                test: /\.png$/,
                use: ['file-loader']
            }
        ]
    },
    devtool: 'source-map',
    plugins: [
        new HtmlWebpackPlugin({
            template: './public/index.html'
        }),
        new DefinePlugin({
            'process.env.LOCALE': JSON.stringify(process.env.LOCALE || 'fr')
        }),
        new CopyWebpackPlugin({
            patterns: [
                { from: 'dist/images', to: 'images' }
            ]
        }),
        new NormalModuleReplacementPlugin(
            /shared\/src\/(.*)\.js/,
            resource => {
                console.log(resource.request);
                resource.request = resource.request.replace('/src/', '/dist/');
            }
        )
    ]
};
