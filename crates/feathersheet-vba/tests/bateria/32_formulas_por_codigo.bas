' Escreve fórmulas pelo código: Formula em faixa (ajusta as referências), FormulaR1C1 e FillDown.
'@dados A1 = 2 | 3
'@dados A2 = 4 | 5
'@dados A3 = 6 | 7
'@espera C1 = 6
'@espera C3 = 42
'@espera D2 = 40
'@espera E1 = 68
'@espera F3 = 13
Sub Teste()
    Range("C1:C3").Formula = "=A1*B1"
    Range("D1:D3").FormulaR1C1 = "=RC[-1]*2"
    Range("E1").Formula = "=SUM(C1:C3)"
    Range("F1").Formula = "=A1+B1"
    Range("F1:F3").FillDown
End Sub
