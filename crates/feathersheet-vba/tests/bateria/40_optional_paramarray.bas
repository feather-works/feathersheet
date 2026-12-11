' Parâmetro Optional com padrão e IsMissing; ParamArray.
'@espera A1 = 15
'@espera A2 = 12.5
'@espera A3 = 10
'@espera A4 = sem
'@espera A5 = com
Function Juros(valor As Double, Optional taxa As Double = 0.5) As Double
    Juros = valor * (1 + taxa)
End Function

Function Soma(ParamArray v() As Variant) As Double
    Dim x As Variant
    For Each x In v
        Soma = Soma + x
    Next x
End Function

Function Tem(Optional x As Variant) As String
    If IsMissing(x) Then Tem = "sem" Else Tem = "com"
End Function

Sub Teste()
    Range("A1").Value = Juros(10)
    Range("A2").Value = Juros(10, 0.25)
    Range("A3").Value = Soma(1, 2, 3, 4)
    Range("A4").Value = Tem()
    Range("A5").Value = Tem(1)
End Sub
