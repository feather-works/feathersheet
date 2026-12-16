' Funções com ParamArray, Optional com valor padrão e IsMissing.
'@espera A1 = 6
'@espera A2 = Oi Ana!
'@espera A3 = Oi Bia?
'@espera A4 = faltou
'@espera A5 = 8
Function Soma(ParamArray v() As Variant) As Double
    Dim x As Variant
    For Each x In v
        Soma = Soma + x
    Next x
End Function

Function Saudar(nome As String, Optional ponto As String = "!") As String
    Saudar = "Oi " & nome & ponto
End Function

Function Dobro(Optional n As Variant) As Variant
    If IsMissing(n) Then
        Dobro = "faltou"
    Else
        Dobro = n * 2
    End If
End Function

Sub Teste()
    Range("A1").Value = Soma(1, 2, 3)
    Range("A2").Value = Saudar("Ana")
    Range("A3").Value = Saudar("Bia", "?")
    Range("A4").Value = Dobro()
    Range("A5").Value = Dobro(4)
End Sub
