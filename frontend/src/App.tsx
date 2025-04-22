import React, { JSX } from 'react';
import { BrowserRouter as Router, Routes, Route } from 'react-router-dom';

const HomePage = () => (
    <div className="main-container">
        <h1>Address Validator</h1>
    </div>
);

const App = (): JSX.Element => {
    return (
        <Router basename="/">
            <Routes>
                <Route path="/" element={<HomePage />} />
            </Routes>
        </Router>
    );
};

export default App;
