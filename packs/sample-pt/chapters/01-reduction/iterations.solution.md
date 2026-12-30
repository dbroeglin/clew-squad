---
id: sol-iterations
exercise: ex-iterations
---
# Indices et solution : itérations d'une matrice symétrique

## Indices <!-- section=hints -->

### Indice 1 <!-- id=hint-1 level=L1 -->

Quel théorème du cours s'applique à $A$, vu sa symétrie ?

### Indice 2 <!-- id=hint-2 level=L2 -->

Cherchez une base orthogonale de vecteurs propres, puis décomposez $X_0$ dans cette base : comment $A$ agit-elle sur chaque composante ?

### Indice 3 <!-- id=hint-3 level=L3 -->

Chaque ligne de $A$ a la même somme : calculez $A(1,1,1)^{\mathsf{T}}$. Testez ensuite $(1,-1,0)^{\mathsf{T}}$, puis cherchez un vecteur orthogonal aux deux premiers.

## Solution <!-- section=solution -->

### Question 1 <!-- part=q1 -->

$A$ est symétrique réelle : d'après le théorème spectral, elle est diagonalisable dans une base orthonormée. Les vecteurs $e=(1,1,1)^{\mathsf{T}}$, $f=(1,-1,0)^{\mathsf{T}}$ et $g=(1,1,-2)^{\mathsf{T}}$ sont deux à deux orthogonaux, et $Ae=e$, $Af=\tfrac13 f$, $Ag=0$. La famille $(e,f,g)$ est donc une base orthogonale de vecteurs propres de $A$.

### Question 2 <!-- part=q2 -->

Les coordonnées de $X_0$ dans la base orthogonale $(e,f,g)$ s'obtiennent par produit scalaire :

$$
X_0=\frac{x+y+z}{3}e+\frac{x-y}{2}f+\frac{x+y-2z}{6}g.
$$

Comme $A^n e=e$, $A^n f=3^{-n}f$ et $A^n g=0$ pour $n\geq 1$, la composante selon $g$ disparaît dès la première itération :

$$
X_n=A^nX_0=\frac{x+y+z}{3}e+\frac{x-y}{2\cdot 3^n}f\qquad(n\geq 1).
$$

### Question 3 <!-- part=q3 -->

Comme $3^{-n}\to 0$, la suite converge :

$$
\lim_{n\to+\infty}X_n=\frac{x+y+z}{3}\begin{pmatrix}1\\1\\1\end{pmatrix}.
$$

Chaque coordonnée tend vers la moyenne des coordonnées initiales.
