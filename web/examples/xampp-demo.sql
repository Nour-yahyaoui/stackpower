-- Run manually in phpMyAdmin or the MySQL client on a TEST server only.
-- This script does not drop anything. If the database already exists, stop and
-- choose a different name rather than running the rest of the script against it.
CREATE DATABASE stackpower_xampp_demo CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
USE stackpower_xampp_demo;
CREATE TABLE clients (id INT PRIMARY KEY, nom VARCHAR(100) NOT NULL, ville VARCHAR(60) NOT NULL);
CREATE TABLE produits (id INT PRIMARY KEY, libelle VARCHAR(100) NOT NULL, prix_tnd DECIMAL(10,3) NOT NULL);
CREATE TABLE commandes (id INT PRIMARY KEY, client_id INT NOT NULL, produit_id INT NOT NULL, quantite INT NOT NULL, statut VARCHAR(20) NOT NULL, FOREIGN KEY (client_id) REFERENCES clients(id), FOREIGN KEY (produit_id) REFERENCES produits(id));
INSERT INTO clients VALUES (1, 'Amine Trabelsi', 'Tunis'), (2, 'Ines Mansouri', 'Sfax');
INSERT INTO produits VALUES (1, 'Filtre industriel', 45.000), (2, 'Gants de securite', 12.500);
INSERT INTO commandes VALUES (1, 1, 1, 2, 'payee'), (2, 2, 2, 4, 'impayee');
