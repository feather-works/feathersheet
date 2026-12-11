' Operadores e arredondamentos com a semântica do VBA.
'@espera A1 = 1
'@espera A2 = 3
'@espera A3 = 1024
'@espera A4 = 2
'@espera A5 = 4
'@espera A6 = -3
'@espera A7 = -2
'@espera A8 = 2
'@espera A9 = TRUE
'@espera A10 = FALSE
'@espera A11 = par
'@espera A12 = 12
Sub Teste()
    Range("A1").Value = 7 Mod 3
    Range("A2").Value = 7 \ 2
    Range("A3").Value = 2 ^ 10
    Range("A4").Value = Round(2.5)
    Range("A5").Value = Round(3.5)
    Range("A6").Value = Int(-2.5)
    Range("A7").Value = Fix(-2.5)
    Range("A8").Value = CInt(2.5)
    Range("A9").Value = "Abacaxi" Like "A*i"
    Range("A10").Value = Not (3 > 2 And 1 > 0)
    Range("A11").Value = IIf(10 Mod 2 = 0, "par", "ímpar")
    Range("A12").Value = Val("12abc")
End Sub
