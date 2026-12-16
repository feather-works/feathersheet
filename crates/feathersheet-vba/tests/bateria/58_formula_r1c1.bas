' FormulaR1C1 de macro gravada numa faixa, soma absoluta R1C1 e a fórmula lida de volta (Range.Formula).
'@dados A1 = 1
'@dados A2 = 2
'@dados A3 = 3
'@espera B1 = 2
'@espera B3 = 6
'@espera C1 = 6
'@espera D1 = A2*2
Sub Teste()
    Range("B1:B3").FormulaR1C1 = "=RC[-1]*2"
    Range("C1").FormulaR1C1 = "=SUM(R1C1:R3C1)"
    Range("D1").Value = Mid(Range("B2").Formula, 2)
End Sub
