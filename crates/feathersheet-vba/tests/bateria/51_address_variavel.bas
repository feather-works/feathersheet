' Address com variável (decide ao rodar) e Resume para um rótulo depois do erro (salta para a frente).
'@espera A1 = B3
'@espera A2 = $B3
'@espera A3 = pulou
Sub Teste()
    Dim rel As Boolean, d As Double, x As Double
    rel = False
    Range("A1").Value = Range("B3").Address(rel, rel)
    Range("A2").Value = Range("B3").Address(RowAbsolute:=rel)
    On Error GoTo Trata
    x = 1 / d
    Range("A3").Value = "nunca"
Depois:
    If IsEmpty(Range("A3").Value) Then Range("A3").Value = "pulou"
    Exit Sub
Trata:
    Resume Depois
End Sub
