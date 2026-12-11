' Auditoria: FillDown com fórmula relativa e absoluta; FillDown de uma linha só copia a de cima (Ctrl+D).
'@dados A1 = 1 | 10
'@dados A2 = 2 | 20
'@dados A3 = 3 | 30
'@dados A4 = 4 | 40
'@dados A5 = 5 | 50
'@dados E1 = 2
'@espera C5 = 100
'@espera C4 = 80
'@espera D6 = x
'@espera F2 = y
Sub Teste()
    Range("C1").Formula = "=B1*$E$1"
    Range("C1:C5").FillDown
    Range("D5").Value = "x"
    Range("D6").FillDown
    Range("F1").Value = "y"
    Range("F1:F2").FillDown
End Sub
